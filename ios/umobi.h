// What the Rust library of an Umobi app has for Swift (crates/umobi/src/apple.rs).
#pragma once
#include <stddef.h>
#include <stdint.h>

/// Does what a word asks for ("open", "copy", "clip", "notify", "sound", "buzz", "keyboard", "around", "fails", "log"). Called from any thread.
typedef void (*umobi_want)(const char *what, const uint8_t *with, size_t length);

/// Starts the page's own thread. `folder`: the main folder. `own`: the app's, or "" if that is the main one.
void umobi_start(const char *folder, const char *own, umobi_want wants);
/// The view's CAMetalLayer, its size in pixels, and how many pixels a point has.
void umobi_surface(void *layer, uint32_t width, uint32_t height, float scale);
/// Before the app goes to the background.
void umobi_gone(void);
/// 0 down, 1 up, 2 moved, 3 taken away; in pixels.
void umobi_touch(int32_t phase, int32_t finger, float x, float y, double at);
void umobi_told(const char *what, const char *with);
