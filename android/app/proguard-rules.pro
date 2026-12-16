-keep class com.vtm.app.MainActivity { native <methods>; *; }

# androidx.security-crypto -> Tink: annotation-only classes are not shipped, ignore them
-dontwarn com.google.errorprone.annotations.**
-dontwarn javax.annotation.**
-dontwarn javax.annotation.concurrent.**

# Tink uses reflection for its protobuf key classes
-keep class com.google.crypto.tink.** { *; }
