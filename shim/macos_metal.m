/* macOS shim: borderless fullscreen NSWindow + CAMetalLayer. */
#import <Cocoa/Cocoa.h>
#import <Metal/Metal.h>
#import <QuartzCore/CAMetalLayer.h>
#import <AudioToolbox/AudioToolbox.h>
#import <CoreText/CoreText.h>
#include "oe_shim.h"

/* The Metal shaders, `shim/shaders/macos.metal`, as build.rs embeds them: they compile at
 * startup, as the Command Line Tools ship no offline `metal` compiler. */
#include "macos_shaders.h"

enum { FRAMES_IN_FLIGHT = 3, SHADOW_MAP = 4096 }; /* The game steps its sun view by this map. */
/* What the world's fragments are told they are drawing when it is the objects on the map. */
enum { MATERIAL_OBJECTS = 8 };
/* And when it is the decals on the ground. */
enum { MATERIAL_DECALS = 9 };
/* And when it is the sea's surface. */
enum { MATERIAL_WATER = 1 };
/* And the ground, with the wash over its pictures. */
enum { MATERIAL_GROUND = 0 };

@interface OeWindow : NSWindow
@end
@implementation OeWindow
- (BOOL)canBecomeKeyWindow { return YES; }
- (BOOL)canBecomeMainWindow { return YES; }
@end

static OeWindow *g_window;
static CAMetalLayer *g_layer;
static id<MTLDevice> g_device;
static id<MTLCommandQueue> g_queue;
static id<MTLRenderPipelineState> g_pipeline;
static id<MTLRenderPipelineState> g_effect_pipeline;
static id<MTLRenderPipelineState> g_world_pipeline;
static id<MTLRenderPipelineState> g_decal_pipeline;
/* The models' see-through parts, into the depth only. */
static id<MTLRenderPipelineState> g_screen_pipeline;
static id<MTLRenderPipelineState> g_shadow_pipeline;
static id<MTLRenderPipelineState> g_image_pipeline;
static id<MTLTexture> g_backdrop;
static id<MTLTexture> g_wash;
static id<MTLDepthStencilState> g_depth_write;
static id<MTLDepthStencilState> g_depth_read;
static id<MTLDepthStencilState> g_depth_ignored;
static id<MTLTexture> g_depth;
static id<MTLTexture> g_mirror;
static id<MTLTexture> g_mirror_depth;
static id<MTLTexture> g_shadow_map;
static id<MTLSamplerState> g_sampler;
static id<MTLSamplerState> g_compare_sampler;
static id<MTLSamplerState> g_tiled_sampler;
static id<MTLTexture> g_pictures;
/* Each frame's lists, then each frame's picture-in-picture's. */
static id<MTLBuffer> g_buffers[FRAMES_IN_FLIGHT * 2];
static dispatch_semaphore_t g_inflight;
static uint32_t g_frame;
static float g_mouse_x, g_mouse_y;
static float g_scale;
static int32_t g_width, g_height;
static BOOL g_captured;
static NSCursor *g_invisible_cursor;

/* A texture for a frame whose shader must have one bound but will not read it. */
static id<MTLTexture> empty_texture(void) {
    static id<MTLTexture> empty;
    if (!empty) {
        MTLTextureDescriptor *desc =
            [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm
                                                               width:1
                                                              height:1
                                                           mipmapped:NO];
        empty = [g_device newTextureWithDescriptor:desc];
    }
    return empty;
}

static id<MTLDepthStencilState> depth_state(MTLCompareFunction compare, BOOL write) {
    MTLDepthStencilDescriptor *desc = [MTLDepthStencilDescriptor new];
    desc.depthCompareFunction = compare;
    desc.depthWriteEnabled = write;
    return [g_device newDepthStencilStateWithDescriptor:desc];
}

static id<MTLTexture> depth_texture(NSUInteger w, NSUInteger h, MTLTextureUsage usage) {
    MTLTextureDescriptor *desc =
        [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatDepth32Float
                                                           width:w
                                                          height:h
                                                       mipmapped:NO];
    desc.usage = usage;
    desc.storageMode = MTLStorageModePrivate;
    return [g_device newTextureWithDescriptor:desc];
}

static void blend_premultiplied(MTLRenderPipelineColorAttachmentDescriptor *color) {
    color.pixelFormat = MTLPixelFormatBGRA8Unorm;
    color.blendingEnabled = YES;
    color.sourceRGBBlendFactor = MTLBlendFactorOne;
    color.destinationRGBBlendFactor = MTLBlendFactorOneMinusSourceAlpha;
    color.sourceAlphaBlendFactor = MTLBlendFactorOne;
    color.destinationAlphaBlendFactor = MTLBlendFactorOneMinusSourceAlpha;
}

/* All the pipelines and states the frame goes through. */
static BOOL make_pipelines(id<MTLLibrary> library) {
    NSError *error = nil;
    MTLRenderPipelineDescriptor *desc = [MTLRenderPipelineDescriptor new];
    desc.depthAttachmentPixelFormat = MTLPixelFormatDepth32Float;
    desc.vertexFunction = [library newFunctionWithName:@"vs"];
    desc.fragmentFunction = [library newFunctionWithName:@"fs"];
    blend_premultiplied(desc.colorAttachments[0]);
    g_pipeline = [g_device newRenderPipelineStateWithDescriptor:desc error:&error];
    desc.vertexFunction = [library newFunctionWithName:@"vs_effect"];
    desc.fragmentFunction = [library newFunctionWithName:@"fs_effect"];
    if (g_pipeline) g_effect_pipeline = [g_device newRenderPipelineStateWithDescriptor:desc error:&error];

    desc = [MTLRenderPipelineDescriptor new];
    desc.depthAttachmentPixelFormat = MTLPixelFormatDepth32Float;
    desc.vertexFunction = [library newFunctionWithName:@"vs_world"];
    desc.fragmentFunction = [library newFunctionWithName:@"fs_world"];
    desc.colorAttachments[0].pixelFormat = MTLPixelFormatBGRA8Unorm;
    if (g_effect_pipeline) g_world_pipeline = [g_device newRenderPipelineStateWithDescriptor:desc error:&error];
    blend_premultiplied(desc.colorAttachments[0]);
    if (g_world_pipeline) g_decal_pipeline = [g_device newRenderPipelineStateWithDescriptor:desc error:&error];
    desc.colorAttachments[0].writeMask = MTLColorWriteMaskNone;
    if (g_decal_pipeline) g_screen_pipeline = [g_device newRenderPipelineStateWithDescriptor:desc error:&error];

    desc = [MTLRenderPipelineDescriptor new];
    desc.depthAttachmentPixelFormat = MTLPixelFormatDepth32Float;
    desc.vertexFunction = [library newFunctionWithName:@"vs_shadow"];
    if (g_screen_pipeline) g_shadow_pipeline = [g_device newRenderPipelineStateWithDescriptor:desc error:&error];

    desc = [MTLRenderPipelineDescriptor new];
    desc.depthAttachmentPixelFormat = MTLPixelFormatDepth32Float;
    desc.vertexFunction = [library newFunctionWithName:@"vs_image"];
    desc.fragmentFunction = [library newFunctionWithName:@"fs_image"];
    desc.colorAttachments[0].pixelFormat = MTLPixelFormatBGRA8Unorm;
    if (g_shadow_pipeline) g_image_pipeline = [g_device newRenderPipelineStateWithDescriptor:desc error:&error];
    if (!g_image_pipeline) {
        NSLog(@"pipeline failed: %@", error);
        return NO;
    }
    g_depth_write = depth_state(MTLCompareFunctionLess, YES);
    g_depth_read = depth_state(MTLCompareFunctionLessEqual, NO);
    g_depth_ignored = depth_state(MTLCompareFunctionAlways, NO);

    MTLSamplerDescriptor *sampler = [MTLSamplerDescriptor new];
    sampler.minFilter = MTLSamplerMinMagFilterLinear;
    sampler.magFilter = MTLSamplerMinMagFilterLinear;
    sampler.sAddressMode = MTLSamplerAddressModeClampToEdge;
    sampler.tAddressMode = MTLSamplerAddressModeClampToEdge;
    g_sampler = [g_device newSamplerStateWithDescriptor:sampler];
    sampler.compareFunction = MTLCompareFunctionLessEqual;
    g_compare_sampler = [g_device newSamplerStateWithDescriptor:sampler];
    MTLSamplerDescriptor *tiled = [MTLSamplerDescriptor new];
    tiled.minFilter = MTLSamplerMinMagFilterLinear;
    tiled.magFilter = MTLSamplerMinMagFilterLinear;
    tiled.mipFilter = MTLSamplerMipFilterLinear;
    tiled.sAddressMode = MTLSamplerAddressModeRepeat;
    tiled.tAddressMode = MTLSamplerAddressModeRepeat;
    g_tiled_sampler = [g_device newSamplerStateWithDescriptor:tiled];
    g_shadow_map = depth_texture(SHADOW_MAP, SHADOW_MAP,
                                 MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead);
    return YES;
}

/* Detaching the OS cursor gives raw deltas, so the game cursor stops exactly at the
 * screen edge even when another monitor sits beyond it. */
static void set_captured(BOOL captured) {
    if (captured == g_captured) return;
    g_captured = captured;
    CGAssociateMouseAndMouseCursorPosition(!captured);
    if (captured) {
        CGDisplayHideCursor(kCGDirectMainDisplay);
        [NSCursor hide];
        /* Presentation options only apply to the active app, so they follow activation.
         * The raised level must not persist while inactive: it would cover system dialogs. */
        NSApp.presentationOptions =
            NSApplicationPresentationHideDock | NSApplicationPresentationHideMenuBar;
        g_window.level = NSMainMenuWindowLevel + 1;
    } else {
        CGDisplayShowCursor(kCGDirectMainDisplay);
        [NSCursor unhide];
        [[NSCursor arrowCursor] set];
        g_window.level = NSNormalWindowLevel;
        NSApp.presentationOptions = NSApplicationPresentationDefault;
    }
}

static void update_size(void) {
    NSRect frame = g_window.screen ? g_window.screen.frame : NSScreen.mainScreen.frame;
    g_scale = (float)(g_window.screen ? g_window.screen : NSScreen.mainScreen).backingScaleFactor;
    g_width = (int32_t)(frame.size.width * g_scale);
    g_height = (int32_t)(frame.size.height * g_scale);
    g_layer.contentsScale = g_scale;
    g_layer.drawableSize = CGSizeMake(g_width, g_height);
}

int32_t oe_init(const char *title, int32_t *width, int32_t *height) {
    @autoreleasepool {
        g_device = MTLCreateSystemDefaultDevice();
        if (!g_device) return 0;
        g_queue = [g_device newCommandQueue];

        NSError *error = nil;
        id<MTLLibrary> library = [g_device newLibraryWithSource:@(kShaderSource) options:nil error:&error];
        if (!library) {
            NSLog(@"shader compile failed: %@", error);
            return 0;
        }
        if (!make_pipelines(library)) return 0;
        g_inflight = dispatch_semaphore_create(FRAMES_IN_FLIGHT);

        g_invisible_cursor = [[NSCursor alloc]
            initWithImage:[[NSImage alloc] initWithSize:NSMakeSize(16, 16)]
                  hotSpot:NSZeroPoint];

        [NSApplication sharedApplication];
        NSApp.activationPolicy = NSApplicationActivationPolicyRegular;
        [NSApp finishLaunching];

        NSScreen *screen = NSScreen.mainScreen;
        g_window = [[OeWindow alloc] initWithContentRect:screen.frame
                                               styleMask:NSWindowStyleMaskBorderless
                                                 backing:NSBackingStoreBuffered
                                                   defer:NO
                                                  screen:screen];
        g_window.title = [NSString stringWithUTF8String:title];
        g_window.releasedWhenClosed = NO;
        g_window.acceptsMouseMovedEvents = YES;
        g_window.collectionBehavior = NSWindowCollectionBehaviorFullScreenPrimary;

        g_layer = [CAMetalLayer layer];
        g_layer.device = g_device;
        g_layer.pixelFormat = MTLPixelFormatBGRA8Unorm;
        g_layer.opaque = YES;
        g_window.contentView.wantsLayer = YES;
        g_window.contentView.layer = g_layer;

        [g_window setFrame:screen.frame display:NO];
        [g_window makeKeyAndOrderFront:nil];
        [NSApp activateIgnoringOtherApps:YES];

        update_size();
        g_mouse_x = g_width / 2.0f;
        g_mouse_y = g_height / 2.0f;
        *width = g_width;
        *height = g_height;
        return 1;
    }
}

/* A number key's event, waiting behind the key-down that the same press also makes. */
static OeEvent g_number_key;

/* The 1 to 9 at this place on the number row, whatever the layout prints, or 0. */
static int32_t number_row_digit(unsigned short key_code) {
    switch (key_code) {
        case 18: return 1;
        case 19: return 2;
        case 20: return 3;
        case 21: return 4;
        case 23: return 5;
        case 22: return 6;
        case 26: return 7;
        case 28: return 8;
        case 25: return 9;
        default: return 0;
    }
}

static int32_t translate(NSEvent *e, OeEvent *out) {
    switch (e.type) {
        case NSEventTypeMouseMoved:
        case NSEventTypeLeftMouseDragged:
        case NSEventTypeRightMouseDragged:
        case NSEventTypeOtherMouseDragged:
            g_mouse_x = fminf(fmaxf(g_mouse_x + (float)e.deltaX * g_scale, 0), g_width - 1);
            g_mouse_y = fminf(fmaxf(g_mouse_y + (float)e.deltaY * g_scale, 0), g_height - 1);
            out->kind = OE_EVENT_MOUSE_MOVE;
            out->x = g_mouse_x;
            out->y = g_mouse_y;
            return 1;
        case NSEventTypeScrollWheel: {
            /* Two fingers swept sideways on a trackpad turn the camera, as twisting them does:
               a third of a degree for each of its fine deltas. */
            float across = (float)e.scrollingDeltaX;
            if (e.hasPreciseScrollingDeltas && fabsf(across) > fabsf((float)e.scrollingDeltaY)) {
                out->kind = OE_EVENT_ROTATE;
                out->y = across / 3.0f;
                return 1;
            }
            /* Trackpads report fine pixel deltas; about 40 of them feel like one notch. */
            float notches = (float)e.scrollingDeltaY;
            if (e.hasPreciseScrollingDeltas) notches /= 40.0f;
            if (notches == 0.0f) return 0;
            out->kind = OE_EVENT_WHEEL;
            out->y = notches;
            return 1;
        }
        case NSEventTypeMagnify:
            out->kind = OE_EVENT_MAGNIFY;
            out->y = (float)e.magnification;
            return 1;
        case NSEventTypeRotate:
            out->kind = OE_EVENT_ROTATE;
            out->y = e.rotation;
            return 1;
        case NSEventTypeRightMouseDown:
            out->kind = OE_EVENT_RIGHT_DOWN;
            return 1;
        case NSEventTypeLeftMouseDown:
            out->kind = OE_EVENT_MOUSE_DOWN;
            return 1;
        case NSEventTypeLeftMouseUp:
            out->kind = OE_EVENT_MOUSE_UP;
            out->a = (e.modifierFlags & NSEventModifierFlagShift) ? 1 : 0;
            return 1;
        case NSEventTypeFlagsChanged:
            out->kind = OE_EVENT_CONTROL;
            out->a = (e.modifierFlags & NSEventModifierFlagControl) ? 1 : 0;
            return 1;
        case NSEventTypeKeyDown:
            if ((e.modifierFlags & NSEventModifierFlagCommand) &&
                [e.charactersIgnoringModifiers isEqualToString:@"q"]) {
                out->kind = OE_EVENT_QUIT;
                return 1;
            }
            out->kind = OE_EVENT_KEY_DOWN;
            switch (e.keyCode) {
                case 53:
                    if (e.ARepeat) return 0;
                    out->a = OE_KEY_ESCAPE;
                    return 1;
                case 36:
                case 76:
                    if (e.ARepeat) return 0;
                    out->a = OE_KEY_ENTER;
                    return 1;
                case 48:
                    if (e.ARepeat) return 0;
                    out->a = OE_KEY_TAB;
                    return 1;
                case 51:
                    out->a = OE_KEY_BACKSPACE;
                    return 1;
                case 126:
                    out->a = OE_KEY_UP;
                    return 1;
                case 125:
                    out->a = OE_KEY_DOWN;
                    return 1;
                default:
                    break;
            }
            out->a = OE_KEY_OTHER;
            if (!(e.modifierFlags & (NSEventModifierFlagCommand | NSEventModifierFlagControl)) &&
                e.characters.length == 1) {
                unichar c = [e.characters characterAtIndex:0];
                if (c >= 0x20 && c <= 0x7E) out->b = c;
            }
            int32_t digit = number_row_digit(e.keyCode);
            if (digit && !e.ARepeat && !(e.modifierFlags & NSEventModifierFlagCommand)) {
                g_number_key = (OeEvent){.kind = OE_EVENT_NUMBER_KEY, .a = digit};
                g_number_key.b = (e.modifierFlags & NSEventModifierFlagControl) ? OE_HELD_CONTROL
                                 : (e.modifierFlags & NSEventModifierFlagShift) ? OE_HELD_SHIFT
                                                                                : OE_HELD_NONE;
            }
            return 1;
        default:
            return 0;
    }
}

int32_t oe_poll_event(OeEvent *event) {
    @autoreleasepool {
        if (g_number_key.kind != OE_EVENT_NONE) {
            *event = g_number_key;
            g_number_key.kind = OE_EVENT_NONE;
            return 1;
        }
        *event = (OeEvent){0};

        /* Release the cursor while another app is in front (Cmd-Tab). */
        BOOL active = NSApp.active;
        if (active != g_captured) {
            set_captured(active);
            event->kind = OE_EVENT_FOCUS;
            event->a = active ? 1 : 0;
            return 1;
        }
        /* AppKit can restore the arrow on its own, for example when the Dock or menu bar
         * hides, and hiding alone does not undo that. Reasserting each frame does. */
        if (g_captured) [g_invisible_cursor set];

        int32_t old_w = g_width, old_h = g_height;
        update_size();
        if (old_w != g_width || old_h != g_height) {
            [g_window setFrame:g_window.screen.frame display:NO];
            g_mouse_x = fminf(g_mouse_x, g_width - 1);
            g_mouse_y = fminf(g_mouse_y, g_height - 1);
            event->kind = OE_EVENT_RESIZE;
            event->a = g_width;
            event->b = g_height;
            return 1;
        }

        for (;;) {
            NSEvent *e = [NSApp nextEventMatchingMask:NSEventMaskAny
                                            untilDate:nil
                                               inMode:NSDefaultRunLoopMode
                                              dequeue:YES];
            if (!e) return 0;
            BOOL handled = translate(e, event);
            /* Keys stay ours: forwarding them would only trigger the system beep. */
            if (e.type != NSEventTypeKeyDown && e.type != NSEventTypeKeyUp) {
                [NSApp sendEvent:e];
            }
            if (handled) return 1;
        }
    }
}

/* Matches `Sky` in the shader, whose float3s are 16 bytes each. */
typedef struct {
    float view[16];
    float sun_view[16];
    float size[2];
    float time;
    int32_t material;
    float camera[4];
    float sun[4];
    float air[4];
    float sunlight[4];
    int32_t mirrored;
    int32_t light_count;
    float wash[2];
    float sea;
    float tint[3]; /* what every color of the world is multiplied by */
    OePointLight lights[OE_MAX_LIGHTS];
} OeSky;

enum { LISTS = 8 };

/* Fills a slot's buffer with these lists, one after another, and notes their offsets. */
static id<MTLBuffer> fill_buffer(uint32_t slot, const void *const lists[LISTS],
                                 const NSUInteger bytes[LISTS], NSUInteger offsets[LISTS]) {
    NSUInteger total = 0;
    for (int i = 0; i < LISTS; i++) total += bytes[i];
    if (total && (!g_buffers[slot] || g_buffers[slot].length < total)) {
        g_buffers[slot] = [g_device newBufferWithLength:total * 2
                                                options:MTLResourceStorageModeShared];
    }
    NSUInteger at = 0;
    for (int i = 0; i < LISTS; i++) {
        offsets[i] = at;
        if (bytes[i]) memcpy((char *)g_buffers[slot].contents + at, lists[i], bytes[i]);
        at += bytes[i];
    }
    return g_buffers[slot];
}

static void draw_list(id<MTLRenderCommandEncoder> encoder, id<MTLBuffer> buffer, NSUInteger offset,
                      uint32_t count) {
    if (!count) return;
    [encoder setVertexBuffer:buffer offset:offset atIndex:0];
    [encoder drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:count];
}

/* The pictures objects are painted with, or a blank one while there are none. */
static id<MTLTexture> pictures(void) {
    if (!g_pictures) {
        MTLTextureDescriptor *desc = [MTLTextureDescriptor new];
        desc.textureType = MTLTextureType2DArray;
        desc.pixelFormat = MTLPixelFormatRGBA8Unorm;
        desc.width = desc.height = 1;
        desc.arrayLength = 1;
        desc.usage = MTLTextureUsageShaderRead;
        g_pictures = [g_device newTextureWithDescriptor:desc];
    }
    return g_pictures;
}

/* What the world's fragments read, in any pass that draws them. */
/* The sky as the models on the map see it: lit by their own light, not the ground's. */
static const OeSky *models_lit(const OeSky *sky, const OeWorld *world) {
    static OeSky models;
    models = *sky;
    memcpy(models.air, world->model_ambient, sizeof(world->model_ambient));
    memcpy(models.sunlight, world->model_sunlight, sizeof(world->model_sunlight));
    return &models;
}

static void bind_world(id<MTLRenderCommandEncoder> encoder, id<MTLTexture> mirror, const OeSky *sky,
                       int32_t material) {
    OeSky mine = *sky;
    mine.material = material;
    [encoder setVertexBytes:&mine length:sizeof(mine) atIndex:1];
    [encoder setFragmentBytes:&mine length:sizeof(mine) atIndex:0];
    [encoder setFragmentTexture:mirror atIndex:0];
    [encoder setFragmentTexture:g_shadow_map atIndex:1];
    [encoder setFragmentSamplerState:g_sampler atIndex:0];
    [encoder setFragmentSamplerState:g_compare_sampler atIndex:1];
    [encoder setFragmentTexture:pictures() atIndex:2];
    [encoder setFragmentSamplerState:g_tiled_sampler atIndex:2];
    [encoder setFragmentTexture:g_wash ? g_wash : empty_texture() atIndex:3];
}

/* The depth of all that is solid, as the sun sees it. */
static void encode_shadows(id<MTLCommandBuffer> commands, id<MTLBuffer> buffer,
                           const NSUInteger offsets[LISTS], const OeWorld *world, const OeSky *sky) {
    MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor renderPassDescriptor];
    pass.depthAttachment.texture = g_shadow_map;
    pass.depthAttachment.loadAction = MTLLoadActionClear;
    pass.depthAttachment.storeAction = MTLStoreActionStore;
    pass.depthAttachment.clearDepth = 1.0;
    id<MTLRenderCommandEncoder> encoder = [commands renderCommandEncoderWithDescriptor:pass];
    [encoder setRenderPipelineState:g_shadow_pipeline];
    [encoder setDepthStencilState:g_depth_write];
    [encoder setDepthBias:1.0 slopeScale:2.0 clamp:0.01];
    [encoder setVertexBytes:sky length:sizeof(*sky) atIndex:1];
    draw_list(encoder, buffer, offsets[0], world->ground_count);
    draw_list(encoder, buffer, offsets[1], world->objects_count);
    draw_list(encoder, buffer, offsets[2], world->casters_count);
    [encoder endEncoding];
}

/* The world seen in the water's mirror, at half the size: its waves blur it anyway. */
static void encode_mirror(id<MTLCommandBuffer> commands, id<MTLBuffer> buffer,
                          const NSUInteger offsets[LISTS], const OeWorld *world, const OeSky *sky,
                          const float size[2]) {
    NSUInteger w = (NSUInteger)size[0] / 2, h = (NSUInteger)size[1] / 2;
    if (!g_mirror || g_mirror.width != w || g_mirror.height != h) {
        MTLTextureDescriptor *desc =
            [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm
                                                               width:w
                                                              height:h
                                                           mipmapped:NO];
        desc.usage = MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead;
        desc.storageMode = MTLStorageModePrivate;
        g_mirror = [g_device newTextureWithDescriptor:desc];
        g_mirror_depth = depth_texture(w, h, MTLTextureUsageRenderTarget);
    }
    MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor renderPassDescriptor];
    pass.colorAttachments[0].texture = g_mirror;
    pass.colorAttachments[0].loadAction = MTLLoadActionClear;
    pass.colorAttachments[0].storeAction = MTLStoreActionStore;
    pass.colorAttachments[0].clearColor = MTLClearColorMake(0, 0, 0, 0);
    pass.depthAttachment.texture = g_mirror_depth;
    pass.depthAttachment.loadAction = MTLLoadActionClear;
    pass.depthAttachment.storeAction = MTLStoreActionDontCare;
    pass.depthAttachment.clearDepth = 1.0;
    OeSky mirrored = *sky;
    memcpy(mirrored.view, world->mirror, sizeof(mirrored.view));
    mirrored.mirrored = 1;
    id<MTLRenderCommandEncoder> encoder = [commands renderCommandEncoderWithDescriptor:pass];
    [encoder setRenderPipelineState:g_world_pipeline];
    [encoder setDepthStencilState:g_depth_write];
    bind_world(encoder, empty_texture(), &mirrored, MATERIAL_GROUND);
    draw_list(encoder, buffer, offsets[0], world->ground_count);
    bind_world(encoder, empty_texture(), models_lit(&mirrored, world), MATERIAL_OBJECTS);
    draw_list(encoder, buffer, offsets[1], world->objects_count);
    [encoder endEncoding];
}

/* The picture-in-picture: its own shadows, then what it shows, in its box of the frame with a
 * depth of its own over what nothing covers, every color tinted. Its water shows the sky, not
 * a mirror image. */
static void encode_pip(id<MTLCommandBuffer> commands, id<MTLTexture> target, uint32_t slot,
                       const OeWorld *world, const OeSky *main_sky) {
    const OePip *pip = world->pip;
    OeWorld seen = *world;
    seen.ground = pip->ground;
    seen.ground_count = pip->ground_count;
    seen.water = pip->water;
    seen.water_count = pip->water_count;
    seen.decals = pip->decals;
    seen.decals_count = pip->decals_count;
    seen.objects = pip->objects;
    seen.objects_count = pip->objects_count;
    seen.casters = pip->casters;
    seen.casters_count = pip->casters_count;
    seen.screens = pip->screens;
    seen.screens_count = pip->screens_count;
    const void *const lists[LISTS] = {seen.ground, seen.objects, seen.casters, NULL,
                                      NULL,        seen.decals,  seen.water,   seen.screens};
    const NSUInteger bytes[LISTS] = {seen.ground_count * sizeof(OeWorldVertex),
                                     seen.objects_count * sizeof(OeWorldVertex),
                                     seen.casters_count * sizeof(OeWorldVertex),
                                     0,
                                     0,
                                     seen.decals_count * sizeof(OeWorldVertex),
                                     seen.water_count * sizeof(OeWorldVertex),
                                     seen.screens_count * sizeof(OeWorldVertex)};
    NSUInteger offsets[LISTS];
    id<MTLBuffer> buffer = fill_buffer(FRAMES_IN_FLIGHT + slot, lists, bytes, offsets);

    OeSky sky = *main_sky;
    memcpy(sky.view, pip->view, sizeof(sky.view));
    memcpy(sky.sun_view, pip->sun_view, sizeof(sky.sun_view));
    memcpy(sky.camera, pip->camera, sizeof(pip->camera));
    memcpy(sky.tint, pip->tint, sizeof(sky.tint));
    if (seen.ground_count) encode_shadows(commands, buffer, offsets, &seen, &sky);

    MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor renderPassDescriptor];
    pass.colorAttachments[0].texture = target;
    pass.colorAttachments[0].loadAction = MTLLoadActionLoad;
    pass.colorAttachments[0].storeAction = MTLStoreActionStore;
    pass.depthAttachment.texture = g_depth;
    pass.depthAttachment.loadAction = MTLLoadActionClear;
    pass.depthAttachment.storeAction = MTLStoreActionDontCare;
    pass.depthAttachment.clearDepth = 1.0;
    id<MTLRenderCommandEncoder> encoder = [commands renderCommandEncoderWithDescriptor:pass];
    /* What nothing covers, the colour the frame is cleared to, tinted. */
    const float *r = pip->rect;
    float shade[4] = {pip->clear[0] * pip->tint[0], pip->clear[1] * pip->tint[1],
                      pip->clear[2] * pip->tint[2], 1.0f};
    float corners[6][2] = {{r[0], r[1]}, {r[0] + r[2], r[1]}, {r[0] + r[2], r[1] + r[3]},
                           {r[0], r[1]}, {r[0] + r[2], r[1] + r[3]}, {r[0], r[1] + r[3]}};
    OeVertex back[6];
    for (int i = 0; i < 6; i++) {
        back[i] = (OeVertex){corners[i][0], corners[i][1], shade[0], shade[1], shade[2], shade[3],
                             0.0f, 0.0f, -1.0f};
    }
    float size[2] = {(float)target.width, (float)target.height};
    [encoder setRenderPipelineState:g_pipeline];
    [encoder setDepthStencilState:g_depth_ignored];
    [encoder setVertexBytes:size length:sizeof(size) atIndex:1];
    [encoder setVertexBytes:back length:sizeof(back) atIndex:0];
    [encoder setFragmentTexture:pictures() atIndex:2];
    [encoder setFragmentSamplerState:g_sampler atIndex:0];
    [encoder drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:6];

    [encoder setViewport:(MTLViewport){r[0], r[1], r[2], r[3], 0.0, 1.0}];
    [encoder setScissorRect:(MTLScissorRect){(NSUInteger)r[0], (NSUInteger)r[1],
                                             (NSUInteger)r[2], (NSUInteger)r[3]}];
    [encoder setRenderPipelineState:g_world_pipeline];
    [encoder setDepthStencilState:g_depth_write];
    bind_world(encoder, empty_texture(), &sky, MATERIAL_GROUND);
    draw_list(encoder, buffer, offsets[0], seen.ground_count);
    if (seen.water_count) {
        bind_world(encoder, empty_texture(), &sky, MATERIAL_WATER);
        draw_list(encoder, buffer, offsets[6], seen.water_count);
    }
    bind_world(encoder, empty_texture(), models_lit(&sky, &seen), MATERIAL_OBJECTS);
    if (seen.screens_count) {
        [encoder setRenderPipelineState:g_screen_pipeline];
        draw_list(encoder, buffer, offsets[7], seen.screens_count);
        [encoder setRenderPipelineState:g_world_pipeline];
    }
    draw_list(encoder, buffer, offsets[1], seen.objects_count);
    if (seen.decals_count) {
        [encoder setRenderPipelineState:g_decal_pipeline];
        [encoder setDepthStencilState:g_depth_read];
        [encoder setDepthBias:-1.0 slopeScale:-2.0 clamp:0.0];
        bind_world(encoder, empty_texture(), models_lit(&sky, &seen), MATERIAL_DECALS);
        draw_list(encoder, buffer, offsets[5], seen.decals_count);
    }
    [encoder endEncoding];
}

/* All of a frame, into a texture. */
static void encode_world(id<MTLCommandBuffer> commands, id<MTLTexture> target, uint32_t slot,
                         const OeWorld *world, float r, float g, float b) {
    const void *const lists[LISTS] = {world->ground, world->objects, world->casters, world->effects,
                                      world->over,   world->decals,  world->water,   world->screens};
    const NSUInteger bytes[LISTS] = {world->ground_count * sizeof(OeWorldVertex),
                                     world->objects_count * sizeof(OeWorldVertex),
                                     world->casters_count * sizeof(OeWorldVertex),
                                     world->effects_count * sizeof(OeEffectVertex),
                                     world->over_count * sizeof(OeVertex),
                                     world->decals_count * sizeof(OeWorldVertex),
                                     world->water_count * sizeof(OeWorldVertex),
                                     world->screens_count * sizeof(OeWorldVertex)};
    NSUInteger offsets[LISTS];
    id<MTLBuffer> buffer = fill_buffer(slot, lists, bytes, offsets);
    float size[2] = {(float)target.width, (float)target.height};

    OeSky sky = {0};
    memcpy(sky.view, world->view, sizeof(sky.view));
    memcpy(sky.sun_view, world->sun_view, sizeof(sky.sun_view));
    sky.size[0] = size[0];
    sky.size[1] = size[1];
    sky.time = world->time;
    memcpy(sky.camera, world->camera, sizeof(world->camera));
    memcpy(sky.sun, world->sun, sizeof(world->sun));
    memcpy(sky.air, world->ambient, sizeof(world->ambient));
    memcpy(sky.sunlight, world->sunlight, sizeof(world->sunlight));
    memcpy(sky.wash, world->wash, sizeof(world->wash));
    if (!g_wash) sky.wash[0] = sky.wash[1] = 0;
    sky.sea = world->sea;
    sky.tint[0] = sky.tint[1] = sky.tint[2] = 1.0f;
    sky.light_count = (int32_t)MIN(world->lights_count, OE_MAX_LIGHTS);
    if (sky.light_count) {
        memcpy(sky.lights, world->lights, sizeof(OePointLight) * (size_t)sky.light_count);
    }

    BOOL has_world = world->ground_count > 0;
    BOOL has_water = has_world && world->water_count > 0;
    if (has_world) encode_shadows(commands, buffer, offsets, world, &sky);
    if (has_water) encode_mirror(commands, buffer, offsets, world, &sky, size);

    if (!g_depth || g_depth.width != target.width || g_depth.height != target.height) {
        g_depth = depth_texture(target.width, target.height, MTLTextureUsageRenderTarget);
    }
    MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor renderPassDescriptor];
    pass.colorAttachments[0].texture = target;
    pass.colorAttachments[0].loadAction = MTLLoadActionClear;
    pass.colorAttachments[0].storeAction = MTLStoreActionStore;
    pass.colorAttachments[0].clearColor = MTLClearColorMake(r, g, b, 1.0);
    pass.depthAttachment.texture = g_depth;
    pass.depthAttachment.loadAction = MTLLoadActionClear;
    pass.depthAttachment.storeAction = MTLStoreActionDontCare;
    pass.depthAttachment.clearDepth = 1.0;
    id<MTLRenderCommandEncoder> encoder = [commands renderCommandEncoderWithDescriptor:pass];
    if (has_world) {
        [encoder setRenderPipelineState:g_world_pipeline];
        [encoder setDepthStencilState:g_depth_write];
        bind_world(encoder, empty_texture(), &sky, MATERIAL_GROUND);
        draw_list(encoder, buffer, offsets[0], world->ground_count);
        if (has_water) {
            bind_world(encoder, g_mirror, &sky, MATERIAL_WATER);
            draw_list(encoder, buffer, offsets[6], world->water_count);
        }
        bind_world(encoder, empty_texture(), models_lit(&sky, world), MATERIAL_OBJECTS);
        /* What is seen through hides what is behind it, as the original writes its depth. */
        if (world->screens_count) {
            [encoder setRenderPipelineState:g_screen_pipeline];
            draw_list(encoder, buffer, offsets[7], world->screens_count);
            [encoder setRenderPipelineState:g_world_pipeline];
        }
        draw_list(encoder, buffer, offsets[1], world->objects_count);
        /* After all that is solid, which hides what lies behind it, and writing no depth. Drawn
         * a little nearer than they are, the more so the more they slant away, so that where a
         * lamp's beam meets the ground at a low angle it shows steadily over it rather than in
         * and out with it from pixel to pixel as the lamp moves. */
        if (world->decals_count) {
            [encoder setRenderPipelineState:g_decal_pipeline];
            [encoder setDepthStencilState:g_depth_read];
            [encoder setDepthBias:-1.0 slopeScale:-2.0 clamp:0.0];
            /* The decals on the ground are unlit; the models' parts among them take their light. */
            bind_world(encoder, empty_texture(), models_lit(&sky, world), MATERIAL_DECALS);
            draw_list(encoder, buffer, offsets[5], world->decals_count);
            [encoder setDepthBias:0.0 slopeScale:0.0 clamp:0.0];
        }
    }
    if (g_backdrop) {
        /* As large as fits, keeping its shape, in the middle. */
        float fit = fminf(size[0] / (float)g_backdrop.width, size[1] / (float)g_backdrop.height);
        float half_w = (float)g_backdrop.width * fit / size[0];
        float half_h = (float)g_backdrop.height * fit / size[1];
        float rect[4] = {-half_w, half_h, half_w, -half_h};
        [encoder setRenderPipelineState:g_image_pipeline];
        [encoder setDepthStencilState:g_depth_ignored];
        [encoder setVertexBytes:rect length:sizeof(rect) atIndex:1];
        [encoder setFragmentTexture:g_backdrop atIndex:0];
        [encoder setFragmentSamplerState:g_sampler atIndex:0];
        [encoder drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:6];
    }
    [encoder setVertexBytes:size length:sizeof(size) atIndex:1];
    if (world->effects_count) {
        [encoder setRenderPipelineState:g_effect_pipeline];
        [encoder setDepthStencilState:g_depth_read];
        draw_list(encoder, buffer, offsets[3], world->effects_count);
    }
    /* The picture-in-picture goes over the world and under what goes over it all. */
    if (world->pip) {
        [encoder endEncoding];
        encode_pip(commands, target, slot, world, &sky);
        MTLRenderPassDescriptor *over = [MTLRenderPassDescriptor renderPassDescriptor];
        over.colorAttachments[0].texture = target;
        over.colorAttachments[0].loadAction = MTLLoadActionLoad;
        over.colorAttachments[0].storeAction = MTLStoreActionStore;
        over.depthAttachment.texture = g_depth;
        over.depthAttachment.loadAction = MTLLoadActionDontCare;
        over.depthAttachment.storeAction = MTLStoreActionDontCare;
        encoder = [commands renderCommandEncoderWithDescriptor:over];
        [encoder setVertexBytes:size length:sizeof(size) atIndex:1];
    }
    if (world->over_count) {
        [encoder setRenderPipelineState:g_pipeline];
        [encoder setDepthStencilState:g_depth_ignored];
        [encoder setFragmentTexture:pictures() atIndex:2];
        [encoder setFragmentSamplerState:g_sampler atIndex:0];
        draw_list(encoder, buffer, offsets[4], world->over_count);
    }
    [encoder endEncoding];
}

void oe_draw_world(const OeWorld *world, float r, float g, float b) {
    @autoreleasepool {
        id<CAMetalDrawable> drawable = [g_layer nextDrawable];
        if (!drawable) return;

        dispatch_semaphore_wait(g_inflight, DISPATCH_TIME_FOREVER);
        uint32_t slot = g_frame++ % FRAMES_IN_FLIGHT;
        id<MTLCommandBuffer> commands = [g_queue commandBuffer];
        encode_world(commands, drawable.texture, slot, world, r, g, b);
        dispatch_semaphore_t inflight = g_inflight;
        [commands addCompletedHandler:^(id<MTLCommandBuffer> done) {
            (void)done;
            dispatch_semaphore_signal(inflight);
        }];
        [commands presentDrawable:drawable];
        [commands commit];
    }
}

void oe_draw(const OeVertex *vertices, uint32_t count, float r, float g, float b) {
    OeWorld world = {.over = vertices, .over_count = count};
    oe_draw_world(&world, r, g, b);
}

void oe_set_backdrop(const uint8_t *rgba, int32_t width, int32_t height) {
    if (!rgba || width <= 0 || height <= 0) {
        g_backdrop = nil;
        return;
    }
    /* A new texture each time, so that none still being drawn from is written over. */
    MTLTextureDescriptor *desc =
        [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA8Unorm
                                                           width:(NSUInteger)width
                                                          height:(NSUInteger)height
                                                       mipmapped:NO];
    desc.usage = MTLTextureUsageShaderRead;
    id<MTLTexture> texture = [g_device newTextureWithDescriptor:desc];
    [texture replaceRegion:MTLRegionMake2D(0, 0, (NSUInteger)width, (NSUInteger)height)
               mipmapLevel:0
                 withBytes:rgba
               bytesPerRow:(NSUInteger)width * 4];
    g_backdrop = texture;
}

void oe_set_pictures(const uint8_t *rgba, int32_t side, int32_t count) {
    if (!rgba || side <= 0 || count <= 0) {
        g_pictures = nil;
        return;
    }
    MTLTextureDescriptor *desc = [MTLTextureDescriptor new];
    desc.textureType = MTLTextureType2DArray;
    desc.pixelFormat = MTLPixelFormatRGBA8Unorm;
    desc.width = desc.height = (NSUInteger)side;
    desc.arrayLength = (NSUInteger)count;
    desc.mipmapLevelCount = (NSUInteger)floor(log2((double)side)) + 1;
    desc.usage = MTLTextureUsageShaderRead;
    /* A new texture, so that none still being drawn from is written over. */
    id<MTLTexture> texture = [g_device newTextureWithDescriptor:desc];
    NSUInteger bytes = (NSUInteger)side * (NSUInteger)side * 4;
    for (NSUInteger layer = 0; layer < (NSUInteger)count; layer++) {
        [texture replaceRegion:MTLRegionMake2D(0, 0, (NSUInteger)side, (NSUInteger)side)
                   mipmapLevel:0
                         slice:layer
                     withBytes:rgba + layer * bytes
                   bytesPerRow:(NSUInteger)side * 4
                 bytesPerImage:bytes];
    }
    id<MTLCommandBuffer> commands = [g_queue commandBuffer];
    id<MTLBlitCommandEncoder> blit = [commands blitCommandEncoder];
    [blit generateMipmapsForTexture:texture];
    [blit endEncoding];
    [commands commit];
    g_pictures = texture;
}

void oe_set_wash(const uint8_t *rgba, int32_t width, int32_t height) {
    if (!rgba || width <= 0 || height <= 0) {
        g_wash = nil;
        return;
    }
    MTLTextureDescriptor *desc =
        [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA8Unorm
                                                           width:(NSUInteger)width
                                                          height:(NSUInteger)height
                                                       mipmapped:NO];
    desc.usage = MTLTextureUsageShaderRead;
    /* A new texture, so that none still being drawn from is written over. */
    id<MTLTexture> texture = [g_device newTextureWithDescriptor:desc];
    [texture replaceRegion:MTLRegionMake2D(0, 0, (NSUInteger)width, (NSUInteger)height)
               mipmapLevel:0
                 withBytes:rgba
               bytesPerRow:(NSUInteger)width * 4];
    g_wash = texture;
}

/* A sound playing on a queue of its own: its samples, how many, and how far the queue has been
 * given them. */
typedef struct {
    AudioQueueRef queue;
    float *samples;
    uint32_t count, queued;
    int32_t loops;
    /* How many of its buffers the queue holds, given samples and not yet played. */
    _Atomic int32_t in_flight;
} Channel;

/* The music, and the lines units speak over it. */
static Channel g_music, g_line;
/* The battlefield's sounds, played over each other, when each ends, and each one's own volume. */
enum { EFFECTS = 16 };
static Channel g_effects[EFFECTS];
static double g_effect_ends[EFFECTS];
static float g_effect_volumes[EFFECTS];
/* How loud the music, the lines and the effects play, as the options set them. */
static float g_music_volume = 1.0f, g_line_volume = 1.0f, g_effects_volume = 1.0f;

static void set_volume(Channel *channel, float volume) {
    if (channel->queue) AudioQueueSetParameter(channel->queue, kAudioQueueParam_Volume, volume);
}

/* Gives the queue the next stretch of samples in this buffer, or lets it run dry at the end. */
static void queue_samples(void *user, AudioQueueRef queue, AudioQueueBufferRef buffer) {
    Channel *channel = user;
    /* A buffer given back has been played, unless it is one being filled the first time. */
    if (buffer->mUserData) channel->in_flight--;
    buffer->mUserData = channel;
    uint32_t room = buffer->mAudioDataBytesCapacity / sizeof(float);
    if (channel->loops && channel->queued >= channel->count) channel->queued = 0;
    uint32_t count = MIN(room, channel->count - channel->queued);
    if (!count) return;
    memcpy(buffer->mAudioData, channel->samples + channel->queued, count * sizeof(float));
    channel->queued += count;
    buffer->mAudioDataByteSize = count * (uint32_t)sizeof(float);
    if (AudioQueueEnqueueBuffer(queue, buffer, 0, NULL) == noErr) channel->in_flight++;
}

static void stop_channel(Channel *channel) {
    if (channel->queue) {
        AudioQueueStop(channel->queue, true);
        AudioQueueDispose(channel->queue, true);
        channel->queue = NULL;
    }
    free(channel->samples);
    channel->samples = NULL;
    channel->count = channel->queued = 0;
    channel->in_flight = 0;
}

static void play_channel(Channel *channel, const float *samples, uint32_t frames,
                         int32_t channels, int32_t rate, int32_t loop) {
    enum { BUFFERS = 3 };
    stop_channel(channel);
    channel->loops = loop;
    if (!samples || !frames || channels <= 0 || rate <= 0) return;
    channel->count = frames * (uint32_t)channels;
    channel->samples = malloc(channel->count * sizeof(float));
    if (!channel->samples) return;
    memcpy(channel->samples, samples, channel->count * sizeof(float));
    uint32_t frame_bytes = (uint32_t)channels * (uint32_t)sizeof(float);
    AudioStreamBasicDescription format = {
        .mSampleRate = rate,
        .mFormatID = kAudioFormatLinearPCM,
        .mFormatFlags = kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
        .mBytesPerPacket = frame_bytes,
        .mFramesPerPacket = 1,
        .mBytesPerFrame = frame_bytes,
        .mChannelsPerFrame = (uint32_t)channels,
        .mBitsPerChannel = 32,
    };
    if (AudioQueueNewOutput(&format, queue_samples, channel, NULL, NULL, 0, &channel->queue) !=
        noErr) {
        channel->queue = NULL;
        stop_channel(channel);
        return;
    }
    /* A quarter of a second in each buffer. */
    for (int i = 0; i < BUFFERS; i++) {
        AudioQueueBufferRef buffer;
        if (AudioQueueAllocateBuffer(channel->queue, (uint32_t)rate / 4 * frame_bytes, &buffer) ==
            noErr) {
            buffer->mUserData = NULL;
            queue_samples(channel, channel->queue, buffer);
        }
    }
    AudioQueueStart(channel->queue, NULL);
}

void oe_stop_sound(void) { stop_channel(&g_music); }

int32_t oe_sound_playing(void) {
    if (!g_music.queue) return 0;
    UInt32 running = 0, size = sizeof(running);
    if (AudioQueueGetProperty(g_music.queue, kAudioQueueProperty_IsRunning, &running, &size) !=
            noErr ||
        !running)
        return 0;
    return g_music.loops || g_music.queued < g_music.count || g_music.in_flight > 0;
}

void oe_play_sound(const float *samples, uint32_t frames, int32_t channels, int32_t rate,
                   int32_t loop) {
    play_channel(&g_music, samples, frames, channels, rate, loop);
    set_volume(&g_music, g_music_volume);
}

void oe_play_line(const float *samples, uint32_t frames, int32_t channels, int32_t rate) {
    play_channel(&g_line, samples, frames, channels, rate, 0);
    set_volume(&g_line, g_line_volume);
}

void oe_stop_line(void) { stop_channel(&g_line); }

void oe_pause_line(int32_t paused) {
    if (!g_line.queue) return;
    if (paused)
        AudioQueuePause(g_line.queue);
    else
        AudioQueueStart(g_line.queue, NULL);
}

void oe_set_volumes(float music, float lines, float effects) {
    g_music_volume = music;
    g_line_volume = lines;
    g_effects_volume = effects;
    set_volume(&g_music, music);
    set_volume(&g_line, lines);
    for (int i = 0; i < EFFECTS; i++) set_volume(&g_effects[i], g_effect_volumes[i] * effects);
}

void oe_play_effect(const float *samples, uint32_t frames, int32_t channels, int32_t rate,
                    float volume) {
    if (!frames || channels <= 0 || rate <= 0) return;
    double now = CACurrentMediaTime();
    /* One that has ended, or else the one that ends soonest. */
    int pick = 0;
    for (int i = 1; i < EFFECTS; i++) {
        if (g_effect_ends[i] < g_effect_ends[pick]) pick = i;
    }
    play_channel(&g_effects[pick], samples, frames, channels, rate, 0);
    g_effect_volumes[pick] = volume;
    set_volume(&g_effects[pick], volume * g_effects_volume);
    g_effect_ends[pick] = now + (double)frames / rate;
}

void oe_alert(const char *title, const char *message) {
    @autoreleasepool {
        CFUserNotificationDisplayAlert(0, kCFUserNotificationStopAlertLevel, NULL, NULL, NULL,
                                       (__bridge CFStringRef)@(title),
                                       (__bridge CFStringRef)@(message), NULL, NULL, NULL, NULL);
    }
}

void oe_shutdown(void) {
    oe_stop_sound();
    stop_channel(&g_line);
    for (int i = 0; i < EFFECTS; i++) stop_channel(&g_effects[i]);
    set_captured(NO);
    [g_window close];
}

int32_t oe_mono_letters(int32_t cell_w, int32_t cell_h, uint8_t *coverage, int32_t *line,
                        int32_t *capital, float *left, float *advance) {
    @autoreleasepool {
        if (!coverage || cell_w <= 6 || cell_h <= 2) return 0;
        /* Sized so that its advance and its whole height fit a cell, with room on either side
           for letters that reach past their advance, as % does. */
        CTFontRef probe = (__bridge CTFontRef)[NSFont monospacedSystemFontOfSize:100.0
                                                                          weight:NSFontWeightRegular];
        if (!probe) return 0;
        UniChar em = 'M';
        CGGlyph glyph;
        CGSize step;
        CTFontGetGlyphsForCharacters(probe, &em, &glyph, 1);
        CTFontGetAdvancesForGlyphs(probe, kCTFontOrientationHorizontal, &glyph, &step, 1);
        CGFloat tall = CTFontGetAscent(probe) + CTFontGetDescent(probe);
        if (step.width <= 0 || tall <= 0) return 0;
        CGFloat size = 100.0 * fmin((cell_w - 6) / step.width, (cell_h - 2) / tall);
        CTFontRef font = (__bridge CTFontRef)[NSFont monospacedSystemFontOfSize:size
                                                                         weight:NSFontWeightRegular];
        CGFloat ascent = CTFontGetAscent(font), descent = CTFontGetDescent(font);
        CGFloat from_top = floor((cell_h - (ascent + descent)) / 2.0 + ascent);
        CGFloat pen = floor((cell_w - step.width * size / 100.0) / 2.0);
        size_t cell = (size_t)cell_w * (size_t)cell_h;
        memset(coverage, 0, cell * 95);
        for (int i = 0; i < 95; i++) {
            UniChar ch = (UniChar)(0x20 + i);
            if (!CTFontGetGlyphsForCharacters(font, &ch, &glyph, 1)) continue;
            /* The context's first row in memory is its top. */
            CGContextRef context =
                CGBitmapContextCreate(coverage + cell * (size_t)i, (size_t)cell_w,
                                      (size_t)cell_h, 8, (size_t)cell_w, NULL,
                                      (CGBitmapInfo)kCGImageAlphaOnly);
            if (!context) continue;
            CGContextSetGrayFillColor(context, 1.0, 1.0);
            CGPoint at = {pen, cell_h - from_top};
            CTFontDrawGlyphs(font, &glyph, &at, 1, context);
            CGContextRelease(context);
        }
        *line = (int32_t)from_top;
        *capital = (int32_t)lround(CTFontGetCapHeight(font));
        *left = (float)pen;
        *advance = (float)(step.width * size / 100.0);
        return 1;
    }
}
