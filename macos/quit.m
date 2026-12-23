// AppKit's Quit menu, Cmd-Q and Dock Quit normally bypass the window's
// close request. Route them through the same cancellable winit event.
#import <AppKit/AppKit.h>
#import <objc/runtime.h>

@interface GYDTQuit : NSObject <NSApplicationDelegate>
@end

@implementation GYDTQuit
+ (void)load {
    [NSNotificationCenter.defaultCenter addObserver:self
        selector:@selector(install:) name:NSApplicationWillFinishLaunchingNotification object:nil];
}

+ (void)install:(NSNotification *)notification {
    NSApplication *app = notification.object;
    // winit owns the delegate and requires it to retain its original class.
    // Add only the optional callback it lacks, leaving all its methods intact.
    SEL selector = @selector(applicationShouldTerminate:);
    Method method = class_getInstanceMethod(self, selector);
    class_addMethod([app.delegate class], selector, method_getImplementation(method),
                    method_getTypeEncoding(method));
}

- (NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication *)app {
    NSWindow *window = app.mainWindow;
    if (!window) {
        for (NSWindow *candidate in app.windows) {
            if (candidate.canBecomeMainWindow) {
                window = candidate;
                break;
            }
        }
    }
    if (!window) return NSTerminateNow;
    dispatch_async(dispatch_get_main_queue(), ^{
        [app unhide:nil];
        if (window.miniaturized) [window deminiaturize:nil];
        [window makeKeyAndOrderFront:nil];
        [window performClose:nil];
    });
    return NSTerminateCancel;
}
@end
