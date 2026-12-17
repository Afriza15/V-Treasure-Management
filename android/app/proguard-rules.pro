-keep class com.vtm.app.MainActivity { native <methods>; *; }

# androidx.security-crypto -> Tink: optional classes are not shipped, ignore them
-dontwarn com.google.errorprone.annotations.**
-dontwarn javax.annotation.**
-dontwarn javax.annotation.concurrent.**
# Tink's online key downloader (unused: this app has no internet permission)
-dontwarn com.google.api.client.**
-dontwarn org.joda.time.**

# Tink uses reflection for its protobuf key classes
-keep class com.google.crypto.tink.** { *; }
