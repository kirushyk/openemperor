/* The whole OS boundary. Every platform shim implements exactly these functions.
 * Rust mirrors this file in src/platform.rs: keep them in step. */
#ifndef OE_SHIM_H
#define OE_SHIM_H

#include <stdint.h>

typedef struct {
    float x, y; /* pixels, origin top-left, y down */
    float r, g, b, a;
    float u, v;  /* where in its picture, 0..1 across and down */
    float layer; /* which of the pictures oe_set_pictures gave it shows, or -1 for none; only
                  * the macOS backend shows pictures so far */
} OeVertex;

enum {
    OE_EVENT_NONE = 0,
    OE_EVENT_QUIT = 1,
    OE_EVENT_RESIZE = 2,     /* a, b = new size in pixels */
    OE_EVENT_MOUSE_MOVE = 3, /* x, y = cursor in pixels, clamped to the screen */
    OE_EVENT_MOUSE_DOWN = 4, /* left button */
    OE_EVENT_MOUSE_UP = 5,   /* left button; a = 1 if Shift was held, otherwise 0 */
    OE_EVENT_KEY_DOWN = 6,   /* a = OE_KEY_*; b = printable ASCII typed, or 0 */
    OE_EVENT_FOCUS = 7,      /* a = 1 when the game gains focus, 0 when it loses it */
    OE_EVENT_WHEEL = 8,      /* y = notches turned, positive away from the player */
    OE_EVENT_RIGHT_DOWN = 9, /* right button; on a Mac trackpad, a two-finger click or tap */
    OE_EVENT_CONTROL = 10,   /* a = 1 when a Control key is pressed, 0 when it is let go */
    OE_EVENT_NUMBER_KEY = 11, /* a = 1 to 9, by place on the number row; b = OE_HELD_*.
                               * Comes as well as the OE_EVENT_KEY_DOWN for that key. */
    OE_EVENT_MAGNIFY = 12,    /* y = how much bigger a trackpad pinch makes things: 0.1 for a
                               * tenth bigger, below 0 for smaller */
    OE_EVENT_ROTATE = 13      /* y = degrees fingers turn on a trackpad, anticlockwise, or
                               * sweep sideways across it */
};

enum {
    OE_HELD_NONE = 0,
    OE_HELD_SHIFT = 1,
    OE_HELD_CONTROL = 2 /* whether or not Shift is held too */
};

enum {
    OE_KEY_OTHER = 0,
    OE_KEY_ESCAPE = 1,
    OE_KEY_BACKSPACE = 2,
    OE_KEY_ENTER = 3,
    OE_KEY_TAB = 4,
    OE_KEY_PAUSE = 5, /* Pause/Break; Mac keyboards have no such key */
    OE_KEY_UP = 6,
    OE_KEY_DOWN = 7
};

typedef struct {
    int32_t kind;
    int32_t a, b;
    float x, y;
} OeEvent;

/* Opens a fullscreen window and confines the cursor. Returns 0 on failure. */
int32_t oe_init(const char *title, int32_t *width, int32_t *height);

/* Returns 1 and fills `event` while events are pending, otherwise 0. */
int32_t oe_poll_event(OeEvent *event);

/* Draws a triangle list and presents. Blocks for vsync. */
void oe_draw(const OeVertex *vertices, uint32_t count, float r, float g, float b);

/* A corner of something solid in the world, placed and lit by the backend. */
typedef struct {
    float x, y, z;
    float normal[3];
    float r, g, b;
    float seen;
    float level;
    float stain[3];   /* where on its unit it is, and how black it goes */
    float picture[3]; /* where on a picture of oe_set_pictures it is, and which; below 0, none */
    float team[3];    /* the house color its picture's house parts take */
    float fog[2];     /* how far into what is seen now and what was ever seen, in squares */
} OeWorldVertex;

/* A corner of something see-through: on the screen, with a depth to test. Premultiplied. */
typedef struct {
    float x, y, depth;
    float r, g, b, a;
} OeEffectVertex;

typedef struct {
    float place[3];
    float radius;
    float color[3];
    float unused;
} OePointLight;

enum { OE_MAX_LIGHTS = 16 };

/* The picture-in-picture: the world as a second camera sees it, drawn in a box of the screen
 * after the frame's world and before what goes over it, every color it shows multiplied by
 * `tint`. */
typedef struct {
    const OeWorldVertex *ground;
    uint32_t ground_count;
    const OeWorldVertex *water;
    uint32_t water_count;
    const OeWorldVertex *decals;
    uint32_t decals_count;
    const OeWorldVertex *objects;
    uint32_t objects_count;
    const OeWorldVertex *casters;
    uint32_t casters_count;
    const OeWorldVertex *screens;
    uint32_t screens_count;
    float view[16];
    float sun_view[16];
    float camera[3];
    float rect[4]; /* x, y, width and height, in pixels from the top left */
    float clear[3]; /* what shows where nothing is, before the tint */
    float tint[3];
} OePip;

/* A frame. Backends without a world pipeline get oe_draw instead. */
typedef struct {
    const OeWorldVertex *ground;
    uint32_t ground_count;
    const OeWorldVertex *water; /* the sea's surface, each corner as deep as its level is below 0 */
    uint32_t water_count;
    const OeWorldVertex *decals; /* unlit, showing their pictures' alpha times their level; a
                                    level below 0 adds the picture as a light's glow */
    uint32_t decals_count;
    const OeWorldVertex *objects;
    uint32_t objects_count;
    const OeWorldVertex *casters;
    uint32_t casters_count;
    const OeWorldVertex *screens; /* drawn into the depth only, before the objects */
    uint32_t screens_count;
    const OeEffectVertex *effects;
    uint32_t effects_count;
    const OeVertex *over;
    uint32_t over_count;
    const OePointLight *lights;
    uint32_t lights_count;
    float time;
    float view[16];   /* by columns */
    float mirror[16]; /* the view as seen in a mirror at the height of the sea */
    float sun_view[16];
    float camera[3];
    float sun[3];
    float ambient[3];  /* the light everything gets */
    float sunlight[3]; /* and what a face turned to the sun gets on top */
    float wash[2];     /* how far along x and z the wash reaches over the ground; 0 for none */
    float sea;         /* how high the sea is, which the mirror is at */
    float model_ambient[3];  /* the light the models on the map get from all around */
    float model_sunlight[3]; /* and what their faces turned to the sun get on top */
    const OePip *pip;        /* NULL for none */
} OeWorld;

/* Draws a frame and presents: the sun's shadow map, the reflection if there is water, then the
 * ground lit per pixel with a depth buffer, the objects, the decals and glows hidden by what is in
 * front of them, the effects tested against it, and what goes over it all. Blocks for vsync. macOS only so far. */
void oe_draw_world(const OeWorld *world, float r, float g, float b);

/* A picture shown under all that each frame draws, as large as fits the screen without
 * changing its shape: rows of RGBA bytes, top row first. It stays until replaced; NULL takes
 * it away. Only the macOS backend shows it so far. */
void oe_set_backdrop(const uint8_t *rgba, int32_t width, int32_t height);

/* The pictures objects are painted with, `count` squares `side` pixels wide, one after
 * another, each of rows of RGBA bytes, top row first. Alpha 0 is a hole; from 128 up, it says
 * how much of the house color shows there: none at 255, all at 128, over the color given. On
 * a decal, alpha is how much of it shows.
 * They stay until replaced. Only the macOS backend paints with them so far. */
void oe_set_pictures(const uint8_t *rgba, int32_t side, int32_t count);

/* The wash laid over the ground's pictures, `width` by `height` pixels of rows of RGBA bytes,
 * top row first: each pixel's color, and in its alpha how much of it shows over the lit ground.
 * It stays until replaced; NULL takes it away. Only the macOS backend shows it so far. */
void oe_set_wash(const uint8_t *rgba, int32_t width, int32_t height);

/* Plays interleaved float samples, once or over and over if `loop` is 1, replacing anything
 * playing. Only the macOS backend makes a sound so far. */
void oe_play_sound(const float *samples, uint32_t frames, int32_t channels, int32_t rate,
                   int32_t loop);

/* Stops the sound, if any is playing. */
void oe_stop_sound(void);

/* Whether the sound is still playing: 0 once it has played out, or the system has stopped
 * it, as it may while the machine sleeps. */
int32_t oe_sound_playing(void);

/* Plays interleaved float samples once over the sound, replacing the line played before, if
 * it is still playing. Only the macOS backend makes a sound so far. */
void oe_play_line(const float *samples, uint32_t frames, int32_t channels, int32_t rate);

/* Stops the line, if one is playing. */
void oe_stop_line(void);

/* Holds the line where it is, if paused is nonzero, or goes on with it from there. */
void oe_pause_line(int32_t paused);

/* How loud, from 0 to 1, the music (and movies) play, the lines units speak, and the sounds
 * of oe_play_effect on top of their own volume: at once for what is playing, and for what
 * plays after. Only the macOS backend makes a sound so far. */
void oe_set_volumes(float music, float lines, float effects);

/* Plays interleaved float samples once at `volume`, 0 to 1, over everything else and over each
 * other, as many at a time as the backend has room for: past that, in place of the one that
 * would end soonest. Only the macOS backend makes a sound so far. */
void oe_play_effect(const float *samples, uint32_t frames, int32_t channels, int32_t rate,
                    float volume);

void oe_shutdown(void);

/* Tells the player something in a message box of the system's and waits until they close it.
 * It needs no oe_init. The Linux backend has none: what it says is on the terminal already. */
void oe_alert(const char *title, const char *message);

/* Draws the system's monospace font's letters for the characters 0x20 to 0x7E, each in a cell
   cell_w by cell_h pixels, one cell after another into `coverage`, rows from the top, each byte
   how much of the pixel the letter covers. The letters stand on row `*line` from a cell's top,
   their capitals are `*capital` pixels tall, each starts `*left` pixels from its cell's left
   and the next `*advance` pixels on from it. Returns 0 when there is no such font. macOS only. */
int32_t oe_mono_letters(int32_t cell_w, int32_t cell_h, uint8_t *coverage, int32_t *line,
                        int32_t *capital, float *left, float *advance);

/* Links between two copies of the game, encrypted by the system's own library: TLS 1.3 over
 * TCP. None of these waits for the network but oe_tls_listen, a moment. macOS only so far. */

/* Listens on a port of the system's choosing, put into `port`, under a certificate made for
 * it, whose SHA-256 goes into `fingerprint`. NULL if it cannot. */
void *oe_tls_listen(uint8_t fingerprint[32], uint16_t *port);
/* The next link that has come in since last asked, still to be opened, or NULL. */
void *oe_tls_accept(void *listener);
void oe_tls_stop(void *listener);
/* Begins a link to a listener whose certificate has this fingerprint, and no other. */
void *oe_tls_connect(const char *host, uint16_t port, const uint8_t fingerprint[32]);
/* 0 while a link is being opened, 1 while it is open, -1 once it is over. */
int32_t oe_tls_state(void *link);
/* Sends bytes, once the link is open if it is not yet. */
void oe_tls_send(void *link, const uint8_t *bytes, uint32_t length);
/* Takes up to `most` of the bytes that have come in, and says how many. */
uint32_t oe_tls_receive(void *link, uint8_t *into, uint32_t most);
/* Ends a link, what was sent on it going out first, and lets go of it. */
void oe_tls_close(void *link);

#endif
