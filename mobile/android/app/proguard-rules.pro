# App Remote, JSON kitaplığını ve kendi türlerini adıyla bulur.
-keep class com.spotify.protocol.** { *; }
-keep class com.google.gson.Gson { *; }
-keep class com.google.gson.GsonBuilder { *; }
-keepattributes Signature,*Annotation*
# Kitaplığın kullanmadığımız isteğe bağlı parçaları.
-dontwarn com.fasterxml.jackson.**
-dontwarn com.spotify.base.annotations.NotNull
