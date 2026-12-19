#import <Cocoa/Cocoa.h>
#import <dlfcn.h>

// The bare Cargo executable has no Info.plist. Bundles use CFBundleIconFile.
void micron_set_dock_icon(const unsigned char *bytes, size_t length) {
    dispatch_async(dispatch_get_main_queue(), ^{
        if ([NSBundle.mainBundle objectForInfoDictionaryKey:@"CFBundleIconFile"]) return;
        NSData *data = [NSData dataWithBytesNoCopy:(void *)bytes length:length freeWhenDone:NO];
        NSImage *icon = [[NSImage alloc] initWithData:data];
        if (icon) NSApp.applicationIconImage = icon;
    });
}

static NSDictionary *fail(NSString *message) { return @{@"error":message}; }

static NSDictionary *capture(NSWindow *w, NSSize size) {
    // Capture only our content area, without title bar, shadow or other apps.
    typedef CGImageRef (*WindowImage)(CGRect, CGWindowListOption, CGWindowID, CGWindowImageOption);
    WindowImage image = (WindowImage)dlsym(RTLD_DEFAULT, "CGWindowListCreateImage");
    if (!image) return fail(@"Window capture unavailable on this system");
    NSRect rect = [w convertRectToScreen:[w.contentView convertRect:w.contentView.bounds toView:nil]];
    rect.origin.y = NSScreen.screens.firstObject.frame.size.height - NSMaxY(rect);
    CGImageRef frame = image(rect,kCGWindowListOptionIncludingWindow,(CGWindowID)w.windowNumber,kCGWindowImageNominalResolution);
    if (!frame) return fail(@"Cannot capture Micron");
    NSBitmapImageRep *bitmap = [[NSBitmapImageRep alloc] initWithCGImage:frame];
    CGImageRelease(frame);
    // A locked session can return a full-sized black image. Never report
    // that as a usable editor screenshot to a client planning its next click.
    BOOL hasContent = NO;
    for (NSInteger y = 0; y < bitmap.pixelsHigh && !hasContent; y += 16) {
        for (NSInteger x = 0; x < bitmap.pixelsWide; x += 16) {
            NSColor *color = [[bitmap colorAtX:x y:y] colorUsingColorSpace:NSColorSpace.sRGBColorSpace];
            if (color.alphaComponent > 0 && (color.redComponent > 0 || color.greenComponent > 0 || color.blueComponent > 0)) {
                hasContent = YES;
                break;
            }
        }
    }
    if (!hasContent) return fail(@"Blank capture. Unlock the desktop and bring Micron to the foreground.");
    NSData *bytes = [bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
    if (!bytes) return fail(@"PNG encoding failed");
    return @{@"format":@"PNG",@"width":@(size.width),@"height":@(size.height),@"base64":[bytes base64EncodedStringWithOptions:0]};
}

static NSDictionary *perform(NSDictionary *q) {
    NSWindow *w=NSApp.mainWindow;
    if (!w) for(NSWindow *candidate in NSApp.windows) { if(candidate.visible && candidate.canBecomeMainWindow && !candidate.sheetParent) {w=candidate; break;} }
    if (!w || !w.visible || w.attachedSheet || NSApp.modalWindow || (NSApp.keyWindow && NSApp.keyWindow!=w))
        return fail(@"Focus the Micron window and dismiss native dialogs first");
    NSSize size=w.contentView.bounds.size;
    NSString *op=q[@"action"];
    if ([op isEqual:@"screenshot"]) return capture(w,size);
    NSString *text=q[@"text"];
    NSArray *mods=q[@"modifiers"];
    NSEventModifierFlags flags=0;
    NSTimeInterval now=NSProcessInfo.processInfo.systemUptime;
    if ([op isEqual:@"type"]) {
        if (!text.length || ![w.firstResponder respondsToSelector:@selector(insertText:replacementRange:)]) return fail(@"Focus a text input");
        [(id<NSTextInputClient>)w.firstResponder insertText:text replacementRange:NSMakeRange(NSNotFound,0)];
        return @{@"sent":@YES};
    }
    BOOL key=[op isEqual:@"key"];
    if (key) {
        if (!text.length) return fail(@"Expected key name");
        NSArray *parts=[text.lowercaseString componentsSeparatedByString:@"+"];
        mods=[(mods ?: @[]) arrayByAddingObjectsFromArray:[parts subarrayWithRange:NSMakeRange(0,parts.count-1)]];
        text=parts.lastObject;
    }
    for (NSString *m in mods) {
        if ([m isEqual:@"cmd"]) flags|=NSEventModifierFlagCommand;
        else if ([m isEqual:@"shift"]) flags|=NSEventModifierFlagShift;
        else if ([m isEqual:@"alt"]) flags|=NSEventModifierFlagOption;
        else if ([m isEqual:@"ctrl"]) flags|=NSEventModifierFlagControl;
        else return fail(@"Unknown modifier");
    }
    if (key) {
        NSDictionary *special=@{@"return":@[@"\r",@36],@"enter":@[@"\r",@36],@"escape":@[@"\033",@53],@"tab":@[@"\t",@48],@"space":@[@" ",@49],@"backspace":@[@"\177",@51],@"delete":@[@"\uf728",@117],@"left":@[@"\uf702",@123],@"right":@[@"\uf703",@124],@"down":@[@"\uf701",@125],@"up":@[@"\uf700",@126]};
        NSString *keys=@"asdfhgzxcv§bqweryt123465=97-80]ou[ip⏎lj'k;\\,/.nm";
        NSArray *pair=special[text];
        if (!pair && text.length!=1) return fail(@"Unknown key");
        NSString *chars=pair?pair[0]:text;
        if(flags&NSEventModifierFlagShift) chars=chars.uppercaseString;
        NSUInteger code=pair?[pair[1] unsignedIntValue]:[keys rangeOfString:text].location;
        if(code==NSNotFound) code=0xffff;
        for (int i=0;i<2;i++){
            NSEvent *e=[NSEvent keyEventWithType:i?NSEventTypeKeyUp:NSEventTypeKeyDown location:NSZeroPoint modifierFlags:flags timestamp:now windowNumber:w.windowNumber context:nil characters:chars charactersIgnoringModifiers:chars isARepeat:NO keyCode:code];
            if (w.keyWindow) [NSApp sendEvent:e]; else [w sendEvent:e];
        }
    } else {
        CGFloat x=[q[@"x"] doubleValue],y=[q[@"y"] doubleValue];
        if (!q[@"x"] || !q[@"y"] || x<0 || y<0 || x>=size.width || y>=size.height) return fail(@"Expected x,y inside the window");
        NSPoint at=NSMakePoint(x,size.height-y);
        if ([op isEqual:@"scroll"]){
            CGEventRef cg=CGEventCreateScrollWheelEvent(NULL,kCGScrollEventUnitPixel,2,-[q[@"dy"] intValue],-[q[@"dx"] intValue]);
            if(!cg)return fail(@"Scroll failed");
            CGEventSetLocation(cg,CGPointMake(at.x,NSScreen.screens.firstObject.frame.size.height-at.y));
            CGEventSetFlags(cg,(CGEventFlags)flags);
            [w sendEvent:[NSEvent eventWithCGEvent:cg]];
            CFRelease(cg);
        } else {
            void (^send)(NSEventType,NSInteger)=^(NSEventType type,NSInteger count){
                NSEvent *e=[NSEvent mouseEventWithType:type location:at modifierFlags:flags timestamp:now windowNumber:w.windowNumber context:nil eventNumber:0 clickCount:count pressure:count?1:0];
                [NSApp postEvent:e atStart:NO];
            };
            if ([op isEqual:@"hover"]) send(NSEventTypeMouseMoved,0);
            else if ([op isEqual:@"down"]) send(NSEventTypeLeftMouseDown,1);
            else if ([op isEqual:@"drag"]) send(NSEventTypeLeftMouseDragged,1);
            else if ([op isEqual:@"up"]) send(NSEventTypeLeftMouseUp,1);
            else if ([op isEqual:@"right_click"]) {send(NSEventTypeRightMouseDown,1);send(NSEventTypeRightMouseUp,1);}
            else if ([op isEqual:@"click"]||[op isEqual:@"double_click"]){
                send(NSEventTypeMouseMoved,0);
                for(int i=1;i<=([op isEqual:@"click"]?1:2);i++){send(NSEventTypeLeftMouseDown,i);send(NSEventTypeLeftMouseUp,i);}
            } else return fail(@"Unknown pointer action");
        }
    }
    return @{@"sent":@YES};
}

char *micron_input(const char *request){
    @autoreleasepool {
        NSDictionary *q=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:request length:strlen(request)] options:0 error:nil];
        __block NSDictionary *result;
        void (^run)(void)=^{
            @try { result=perform(q); }
            @catch(NSException *e){result=fail(@"Micron could not handle that input");}
        };
        if (NSThread.isMainThread) run(); else dispatch_sync(dispatch_get_main_queue(),run);
        NSData *data=[NSJSONSerialization dataWithJSONObject:result options:0 error:nil];
        return strdup([[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding].UTF8String);
    }
}
