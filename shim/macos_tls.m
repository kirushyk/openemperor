/* macOS shim: links between two copies of the game, TLS 1.3 over TCP, by the system's own
 * Network and Security frameworks. */
#import <Foundation/Foundation.h>
#import <Network/Network.h>
#import <Security/Security.h>
#import <CommonCrypto/CommonDigest.h>
#include "oe_shim.h"

/* As much as is kept of what has come in before more is taken from the network. */
enum { MOST_WAITING = 1 << 20, AT_ONCE = 1 << 16 };
/* How long a listener may take to be ready. */
static const int64_t LISTEN_WITHIN = 5 * NSEC_PER_SEC;

static dispatch_queue_t tls_queue(void) {
    static dispatch_queue_t queue;
    static dispatch_once_t once;
    dispatch_once(&once, ^{ queue = dispatch_queue_create("openemperor.tls", DISPATCH_QUEUE_SERIAL); });
    return queue;
}

/* One value of DER: its tag, its length, and these bytes. */
static NSData *der(uint8_t tag, NSData *content) {
    NSMutableData *out = [NSMutableData dataWithBytes:&tag length:1];
    NSUInteger length = content.length;
    /* In as few bytes as it takes, as DER has it: after 0x81 one more, after 0x82 two. */
    uint8_t bytes[3] = {0x82, (uint8_t)(length >> 8), (uint8_t)length};
    if (length < 0x100) bytes[1] = 0x81;
    NSUInteger from = length < 0x80 ? 2 : length < 0x100 ? 1 : 0;
    [out appendBytes:bytes + from length:sizeof bytes - from];
    [out appendData:content];
    return out;
}

static NSData *joined(NSArray<NSData *> *parts) {
    NSMutableData *out = [NSMutableData data];
    for (NSData *part in parts) [out appendData:part];
    return out;
}

static NSData *text(const char *s) { return [NSData dataWithBytes:s length:strlen(s)]; }

/* A certificate of X.509 for this key, signed by itself: all that a listener shows of who it
 * is, told apart by its fingerprint. */
static NSData *certificate_for(SecKeyRef key) {
    static const uint8_t VERSION[] = {0xa0, 3, 2, 1, 2}, SERIAL[] = {2, 1, 1};
    /* ecdsa-with-SHA256; a common name; and a public key on P-256, up to its point. */
    static const uint8_t SIGNED_WITH[] = {0x30, 10, 6, 8, 0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 3, 2};
    static const uint8_t COMMON_NAME[] = {6, 3, 0x55, 4, 3};
    static const uint8_t ON_P256[] = {0x30, 0x59, 0x30, 0x13, 6,    7,    0x2a, 0x86, 0x48,
                                      0xce, 0x3d, 2,    1,    6,    8,    0x2a, 0x86, 0x48,
                                      0xce, 0x3d, 3,    1,    7,    3,    0x42, 0};
#define BYTES(a) [NSData dataWithBytes:a length:sizeof a]
    SecKeyRef public_key = SecKeyCopyPublicKey(key);
    NSData *point = public_key ? CFBridgingRelease(SecKeyCopyExternalRepresentation(public_key, NULL)) : nil;
    if (public_key) CFRelease(public_key);
    if (!point) return nil;
    NSData *name = der(0x30, der(0x31, der(0x30, joined(@[BYTES(COMMON_NAME), der(0x0c, text("OpenEmperor"))]))));
    NSData *valid = der(0x30, joined(@[der(0x17, text("200101000000Z")), der(0x17, text("491231235959Z"))]));
    NSData *body = der(0x30, joined(@[BYTES(VERSION), BYTES(SERIAL), BYTES(SIGNED_WITH), name, valid, name,
                                      joined(@[BYTES(ON_P256), point])]));
    NSData *signature = CFBridgingRelease(SecKeyCreateSignature(
        key, kSecKeyAlgorithmECDSASignatureMessageX962SHA256, (__bridge CFDataRef)body, NULL));
    if (!signature) return nil;
    uint8_t no_spare_bits = 0;
    NSData *bits = joined(@[[NSData dataWithBytes:&no_spare_bits length:1], signature]);
    return der(0x30, joined(@[body, BYTES(SIGNED_WITH), der(0x03, bits)]));
#undef BYTES
}

/* A new key and its certificate, kept in memory alone, and the certificate's fingerprint. */
static sec_identity_t new_identity(uint8_t fingerprint[32]) {
    NSDictionary *wanted = @{
        (id)kSecAttrKeyType : (id)kSecAttrKeyTypeECSECPrimeRandom,
        (id)kSecAttrKeySizeInBits : @256,
        (id)kSecPrivateKeyAttrs : @{(id)kSecAttrIsPermanent : @NO},
    };
    SecKeyRef key = SecKeyCreateRandomKey((__bridge CFDictionaryRef)wanted, NULL);
    if (!key) return nil;
    sec_identity_t identity = nil;
    NSData *bytes = certificate_for(key);
    SecCertificateRef certificate = bytes ? SecCertificateCreateWithData(NULL, (__bridge CFDataRef)bytes) : NULL;
    SecIdentityRef pair = certificate ? SecIdentityCreate(NULL, certificate, key) : NULL;
    if (pair) {
        identity = sec_identity_create(pair);
        CC_SHA256(bytes.bytes, (CC_LONG)bytes.length, fingerprint);
        CFRelease(pair);
    }
    if (certificate) CFRelease(certificate);
    CFRelease(key);
    return identity;
}

/* TCP that sends at once, under TLS 1.3 set up further by this block. */
static nw_parameters_t secured(void (^configure)(sec_protocol_options_t)) {
    return nw_parameters_create_secure_tcp(
        ^(nw_protocol_options_t tls) {
            sec_protocol_options_t options = nw_tls_copy_sec_protocol_options(tls);
            sec_protocol_options_set_min_tls_protocol_version(options, tls_protocol_version_TLSv13);
            configure(options);
        },
        ^(nw_protocol_options_t tcp) { nw_tcp_options_set_no_delay(tcp, true); });
}

@interface OeTlsLink : NSObject
@end
@implementation OeTlsLink {
  @public
    nw_connection_t connection;
    NSMutableData *waiting;
    int32_t state;
    BOOL receiving;
}

- (instancetype)initWith:(nw_connection_t)made {
    self = [super init];
    connection = made;
    waiting = [NSMutableData data];
    __weak OeTlsLink *weak = self;
    nw_connection_set_queue(made, tls_queue());
    nw_connection_set_state_changed_handler(made, ^(nw_connection_state_t now, nw_error_t error) {
        OeTlsLink *link = weak;
        if (!link) return;
        if (now == nw_connection_state_ready) {
            [link become:1];
            [link receive];
        } else if (now == nw_connection_state_failed || now == nw_connection_state_cancelled ||
                   (now == nw_connection_state_waiting && error)) {
            /* Waiting is for a way there that may come up: there is nobody to play with yet. */
            [link become:-1];
        }
    });
    nw_connection_start(made);
    return self;
}

- (void)become:(int32_t)now {
    @synchronized(self) {
        if (state >= 0) state = now;
    }
}

/* Takes in what comes next, and what comes after that, for as long as there is room. */
- (void)receive {
    @synchronized(self) {
        if (receiving || state != 1 || waiting.length >= MOST_WAITING) return;
        receiving = YES;
    }
    __weak OeTlsLink *weak = self;
    nw_connection_receive(connection, 1, AT_ONCE,
                          ^(dispatch_data_t data, nw_content_context_t context, bool done, nw_error_t error) {
        (void)context;
        OeTlsLink *link = weak;
        if (!link) return;
        @synchronized(link) {
            if (data) {
                dispatch_data_apply(data, ^bool(dispatch_data_t part, size_t at, const void *bytes, size_t size) {
                    (void)part;
                    (void)at;
                    [link->waiting appendBytes:bytes length:size];
                    return true;
                });
            }
            link->receiving = NO;
        }
        /* With nothing in it, the end of what the other side sends. */
        if (error || (done && !data)) [link become:-1];
        [link receive];
    });
}
@end

@interface OeTlsListener : NSObject
@end
@implementation OeTlsListener {
  @public
    nw_listener_t listener;
    NSMutableArray<OeTlsLink *> *come;
}
@end

void *oe_tls_listen(uint8_t fingerprint[32], uint16_t *port) {
    sec_identity_t identity = new_identity(fingerprint);
    if (!identity) return NULL;
    OeTlsListener *made = [OeTlsListener new];
    made->come = [NSMutableArray array];
    made->listener = nw_listener_create(secured(^(sec_protocol_options_t options) {
        sec_protocol_options_set_local_identity(options, identity);
    }));
    if (!made->listener) return NULL;
    dispatch_semaphore_t settled = dispatch_semaphore_create(0);
    __block BOOL ready = NO;
    nw_listener_set_queue(made->listener, tls_queue());
    nw_listener_set_state_changed_handler(made->listener, ^(nw_listener_state_t state, nw_error_t error) {
        (void)error;
        if (state == nw_listener_state_ready) ready = YES;
        if (state == nw_listener_state_ready || state == nw_listener_state_failed) dispatch_semaphore_signal(settled);
    });
    NSMutableArray<OeTlsLink *> *come = made->come;
    nw_listener_set_new_connection_handler(made->listener, ^(nw_connection_t connection) {
        OeTlsLink *link = [[OeTlsLink alloc] initWith:connection];
        @synchronized(come) {
            [come addObject:link];
        }
    });
    nw_listener_start(made->listener);
    long late = dispatch_semaphore_wait(settled, dispatch_time(DISPATCH_TIME_NOW, LISTEN_WITHIN));
    if (late || !ready) {
        nw_listener_cancel(made->listener);
        return NULL;
    }
    *port = nw_listener_get_port(made->listener);
    return (void *)CFBridgingRetain(made);
}

void *oe_tls_accept(void *from) {
    OeTlsListener *listener = (__bridge OeTlsListener *)from;
    @synchronized(listener->come) {
        OeTlsLink *link = listener->come.firstObject;
        if (!link) return NULL;
        [listener->come removeObjectAtIndex:0];
        return (void *)CFBridgingRetain(link);
    }
}

void oe_tls_stop(void *from) {
    OeTlsListener *listener = CFBridgingRelease(from);
    nw_listener_cancel(listener->listener);
}

void *oe_tls_connect(const char *host, uint16_t port, const uint8_t fingerprint[32]) {
    NSData *wanted = [NSData dataWithBytes:fingerprint length:32];
    nw_parameters_t parameters = secured(^(sec_protocol_options_t options) {
        sec_protocol_options_set_verify_block(
            options,
            ^(sec_protocol_metadata_t metadata, sec_trust_t given, sec_protocol_verify_complete_t complete) {
                (void)metadata;
                SecTrustRef trust = sec_trust_copy_ref(given);
                NSArray *chain = CFBridgingRelease(SecTrustCopyCertificateChain(trust));
                NSData *bytes = chain.count ? CFBridgingRelease(SecCertificateCopyData((__bridge SecCertificateRef)chain[0])) : nil;
                uint8_t shown[32];
                CC_SHA256(bytes.bytes, (CC_LONG)bytes.length, shown);
                complete(bytes && !memcmp(shown, wanted.bytes, sizeof shown));
                CFRelease(trust);
            },
            tls_queue());
    });
    char port_text[8];
    snprintf(port_text, sizeof port_text, "%u", port);
    nw_connection_t connection = nw_connection_create(nw_endpoint_create_host(host, port_text), parameters);
    return connection ? (void *)CFBridgingRetain([[OeTlsLink alloc] initWith:connection]) : NULL;
}

int32_t oe_tls_state(void *at) {
    OeTlsLink *link = (__bridge OeTlsLink *)at;
    @synchronized(link) {
        return link->state;
    }
}

void oe_tls_send(void *at, const uint8_t *bytes, uint32_t length) {
    OeTlsLink *link = (__bridge OeTlsLink *)at;
    dispatch_data_t data = dispatch_data_create(bytes, length, NULL, DISPATCH_DATA_DESTRUCTOR_DEFAULT);
    __weak OeTlsLink *weak = link;
    nw_connection_send(link->connection, data, NW_CONNECTION_DEFAULT_MESSAGE_CONTEXT, false, ^(nw_error_t error) {
        if (error) [weak become:-1];
    });
}

uint32_t oe_tls_receive(void *at, uint8_t *into, uint32_t most) {
    OeTlsLink *link = (__bridge OeTlsLink *)at;
    uint32_t taken;
    @synchronized(link) {
        taken = (uint32_t)MIN((NSUInteger)most, link->waiting.length);
        memcpy(into, link->waiting.bytes, taken);
        [link->waiting replaceBytesInRange:NSMakeRange(0, taken) withBytes:NULL length:0];
    }
    if (taken) [link receive];
    return taken;
}

void oe_tls_close(void *at) {
    OeTlsLink *link = CFBridgingRelease(at);
    /* What was sent goes out first. */
    nw_connection_cancel(link->connection);
}
