#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#include <math.h>
#include <stdint.h>
#include <unistd.h>

typedef void (*CaptureDone)(uint64_t, const unsigned char *, size_t, size_t, const char *);

static NSMutableDictionary<NSString *, SCContentFilter *> *filters;

bool rg_screen_access(void) {
    return CGPreflightScreenCaptureAccess();
}

bool rg_request_screen_access(void) {
    return CGRequestScreenCaptureAccess();
}

bool rg_mouse_down(void) {
    return CGEventSourceButtonState(kCGEventSourceStateCombinedSessionState, kCGMouseButtonLeft);
}

void rg_present_overlay(void) {
    for (NSWindow *window in NSApp.windows) {
        if (!window.isVisible || ![window.title isEqualToString:@"RustGambit · Select board"]) continue;
        window.hidesOnDeactivate = NO;
        window.level = NSPopUpMenuWindowLevel;
        NSWindowCollectionBehavior flags = NSWindowCollectionBehaviorCanJoinAllApplications |
            NSWindowCollectionBehaviorCanJoinAllSpaces | NSWindowCollectionBehaviorFullScreenAuxiliary;
        if (window.collectionBehavior != flags) window.collectionBehavior = flags;
        if (!window.isOnActiveSpace || !(window.occlusionState & NSWindowOcclusionStateVisible))
            [window orderFrontRegardless];
    }
}

static void deliver_image(CGImageRef image, uint64_t token, CaptureDone done) {
    size_t width = CGImageGetWidth(image), height = CGImageGetHeight(image);
    CGColorSpaceRef color = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef bitmap = CGBitmapContextCreate(NULL, width, height, 8, width * 4, color,
                                                kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst);
    CGColorSpaceRelease(color);
    if (!bitmap) {
        done(token, NULL, 0, 0, "Screen bitmap could not be created");
        return;
    }
    CGContextDrawImage(bitmap, CGRectMake(0, 0, width, height), image);
    done(token, CGBitmapContextGetData(bitmap), width, height, NULL);
    CGContextRelease(bitmap);
}

static void capture_image(SCContentFilter *filter, CGDirectDisplayID display, NSString *key,
                          uint64_t token, CaptureDone done) {
    CGRect bounds = CGDisplayBounds(display);
    CGFloat ratio = MIN(1.0, 1720.0 / MAX(bounds.size.width, bounds.size.height));
    SCStreamConfiguration *config = [[SCStreamConfiguration alloc] init];
    config.width = (size_t)round(bounds.size.width * ratio);
    config.height = (size_t)round(bounds.size.height * ratio);
    config.showsCursor = NO;
    [SCScreenshotManager captureImageWithFilter:filter configuration:config
                            completionHandler:^(CGImageRef image, NSError *error) {
        @autoreleasepool {
            if (image) {
                deliver_image(image, token, done);
            } else {
                @synchronized([SCContentFilter class]) {
                    [filters removeObjectForKey:key];
                }
                done(token, NULL, 0, 0, error.localizedDescription.UTF8String ?: "Screen capture failed");
            }
        }
    }];
}

void rg_capture(double x, double y, uint64_t token, CaptureDone done) {
    @autoreleasepool {
        CGDirectDisplayID display = 0;
        uint32_t count = 0;
        if (CGGetDisplaysWithPoint(CGPointMake(x, y), 1, &display, &count) != kCGErrorSuccess || !count) {
            done(token, NULL, 0, 0, "Display is unavailable");
            return;
        }
        NSString *key = [NSString stringWithFormat:@"%u", display];
        SCContentFilter *cached;
        @synchronized([SCContentFilter class]) {
            if (!filters) filters = [NSMutableDictionary dictionary];
            cached = filters[key];
        }
        if (cached) {
            capture_image(cached, display, key, token, done);
            return;
        }

        [SCShareableContent getShareableContentExcludingDesktopWindows:NO onScreenWindowsOnly:NO
                                                   completionHandler:^(SCShareableContent *content, NSError *error) {
            @autoreleasepool {
                SCDisplay *screen = nil;
                for (SCDisplay *candidate in content.displays) {
                    if (candidate.displayID == display) {
                        screen = candidate;
                        break;
                    }
                }
                if (!screen) {
                    done(token, NULL, 0, 0, error.localizedDescription.UTF8String ?: "Display is unavailable");
                    return;
                }

                NSMutableArray<SCRunningApplication *> *excluded = [NSMutableArray array];
                BOOL excludesSelf = NO;
                for (SCRunningApplication *app in content.applications) {
                    if (app.processID == getpid()) excludesSelf = YES;
                    if (app.processID == getpid() || [app.bundleIdentifier isEqualToString:@"org.rustgambit.desktop"]) {
                        [excluded addObject:app];
                    }
                }

                NSMutableArray<SCWindow *> *own_windows = [NSMutableArray array];
                for (SCWindow *window in content.windows) {
                    if (window.owningApplication.processID != getpid() &&
                        ![window.owningApplication.bundleIdentifier isEqualToString:@"org.rustgambit.desktop"]) continue;
                    [own_windows addObject:window];
                }

                SCContentFilter *filter = excludesSelf
                    ? [[SCContentFilter alloc] initWithDisplay:screen excludingApplications:excluded exceptingWindows:@[]]
                    : [[SCContentFilter alloc] initWithDisplay:screen excludingWindows:own_windows];

                if (excludesSelf) {
                    @synchronized([SCContentFilter class]) {
                        if (filters.count >= 12) [filters removeAllObjects];
                        filters[key] = filter;
                    }
                }
                capture_image(filter, display, key, token, done);
            }
        }];
    }
}

int rg_screens(double *rects) {
    uint32_t count=0;
    CGDirectDisplayID ids[32];
    if(CGGetActiveDisplayList(32,ids,&count)!=kCGErrorSuccess) return 0;
    for(uint32_t i=0;i<count;++i){
        CGRect rect=CGDisplayBounds(ids[i]);
        rects[4*i]=rect.origin.x;
        rects[4*i+1]=rect.origin.y;
        rects[4*i+2]=rect.size.width;
        rects[4*i+3]=rect.size.height;
    }
    return count;
}

// An ordinary NSWindow belongs to its app's Stage Manager set even with
// CanJoinAllSpaces. A nonactivating panel can follow another app fullscreen.
@interface RGOverlayView : NSImageView
@end
@implementation RGOverlayView
- (BOOL)acceptsFirstMouse:(NSEvent *)event { return YES; }
- (void)mouseDown:(NSEvent *)event { [self.window performWindowDragWithEvent:event]; }
@end

static NSPanel *overlays[2];
static NSImage *drawing;

void rg_hide_panel(bool meter) {
    [overlays[meter] orderOut:nil];
}

void rg_begin_panel(bool meter, float x, float y, float width, float height) {
    NSRect frame = NSMakeRect(x, NSMaxY(NSScreen.screens.firstObject.frame) - y - height,
                              width, height);
    NSPanel *panel = overlays[meter];
    if (!panel) {
        panel = [[NSPanel alloc] initWithContentRect:frame
            styleMask:NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel
            backing:NSBackingStoreBuffered defer:NO];
        panel.title = meter ? @"RustGambit · Evaluation" : @"RustGambit · Moves";
        panel.floatingPanel = YES;
        panel.level = NSPopUpMenuWindowLevel;
        panel.hidesOnDeactivate = NO;
        panel.opaque = NO;
        panel.backgroundColor = NSColor.clearColor;
        panel.hasShadow = NO;
        panel.ignoresMouseEvents = !meter;
        panel.animationBehavior = NSWindowAnimationBehaviorNone;
        panel.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllApplications |
            NSWindowCollectionBehaviorCanJoinAllSpaces | NSWindowCollectionBehaviorFullScreenAuxiliary |
            NSWindowCollectionBehaviorTransient | NSWindowCollectionBehaviorStationary |
            NSWindowCollectionBehaviorIgnoresCycle;
        RGOverlayView *view = [[RGOverlayView alloc] initWithFrame:NSMakeRect(0,0,width,height)];
        view.imageScaling = NSImageScaleAxesIndependently;
        panel.contentView = view;
        overlays[meter] = panel;
    }
    // Preserve the user's drag position across score updates.
    if (!meter || !panel.screen) [panel setFrame:frame display:NO];
    drawing = [[NSImage alloc] initWithSize:frame.size];
    [drawing lockFocusFlipped:YES];
}

void rg_end_panel(bool meter) {
    [drawing unlockFocus];
    NSPanel *panel = overlays[meter];
    ((RGOverlayView *)panel.contentView).image = drawing;
    drawing = nil;
    [panel orderFrontRegardless];
}

static NSColor *rgb(uint32_t c) {
    return [NSColor colorWithSRGBRed:((c >> 16) & 255)/255.0 green:((c >> 8) & 255)/255.0
                               blue:(c & 255)/255.0 alpha:1];
}
void rg_path(const float *points, size_t count, float width, uint32_t stroke, uint32_t fill) {
    NSBezierPath *path = [NSBezierPath bezierPath];
    [path moveToPoint:NSMakePoint(points[0],points[1])];
    for (size_t i=1; i<count; ++i)
        [path lineToPoint:NSMakePoint(points[2*i],points[2*i+1])];
    if (count > 2) {
        [path closePath];
        [rgb(fill) setFill];
        [path fill];
    }
    path.lineWidth = width;
    [rgb(stroke) setStroke];
    [path stroke];
}
void rg_box(float x, float y, float w, float h, float radius, uint32_t color) {
    [rgb(color) setFill];
    [[NSBezierPath bezierPathWithRoundedRect:NSMakeRect(x,y,w,h) xRadius:radius yRadius:radius] fill];
}
void rg_label(float x, float y, const char *text, float size, uint32_t color) {
    NSString *string = [NSString stringWithUTF8String:text];
    NSDictionary *attributes = @{NSFontAttributeName:[NSFont systemFontOfSize:size],
                                 NSForegroundColorAttributeName:rgb(color)};
    NSSize bounds = [string sizeWithAttributes:attributes];
    [string drawAtPoint:NSMakePoint(x-bounds.width/2,y-bounds.height/2) withAttributes:attributes];
}
