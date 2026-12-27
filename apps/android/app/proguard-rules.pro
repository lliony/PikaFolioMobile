-keep class com.sun.jna.** { *; }
-keep interface com.sun.jna.** { *; }
-keep class uniffi.pika_core.** { *; }
-keep interface uniffi.pika_core.** { *; }
-keep class * implements com.sun.jna.Library { *; }
-keep class * implements com.sun.jna.Callback { *; }
-keep class * extends com.sun.jna.Structure { *; }
-keep class uniffi.pika_core.** extends java.lang.Exception { *; }
-keepattributes *Annotation*,InnerClasses,EnclosingMethod,Signature,Exceptions

# JNA Native 的桌面窗口句柄接口仅用于 AWT，Android 不调用这些接口。
-dontwarn java.awt.Component
-dontwarn java.awt.GraphicsEnvironment
-dontwarn java.awt.HeadlessException
-dontwarn java.awt.Window
