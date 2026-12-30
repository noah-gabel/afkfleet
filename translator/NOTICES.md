# What the translator's image carries

afkfleet's own part of the image, the keeper and the plugin, is licensed under GPL-3.0-or-later. Its source is `translator/` at the image's version in <https://github.com/noah-gabel/afkfleet>. The rest is other people's work, taken unchanged from where they publish it. This file is in the image as `/opt/translator/NOTICES.md`.

## ViaProxy

`/opt/translator/ViaProxy.jar` is ViaProxy's official release 3.5.1, licensed under GPL-3.0. Its source: <https://github.com/ViaVersion/ViaProxy/tree/v3.5.1>. The files in `/opt/translator/native` are five native libraries out of that jar, for the image's architecture.

The jar holds the licences it was published with, at its top level (`LICENSE_…`) and in `META-INF`. It bundles these libraries:

| License | What |
| --- | --- |
| GPL-3.0 | ViaProxy, [ViaBedrock](https://github.com/ViaVersionAddons/ViaBedrock) 0.0.33 (commit `a85ab109`), [ViaLegacy](https://github.com/ViaVersion/ViaLegacy) 3.1.0, [ViaVersion](https://github.com/ViaVersion/ViaVersion) 5.13.2, [ViaBackwards](https://github.com/ViaVersion/ViaBackwards) 5.13.2, [ViaRewind](https://github.com/ViaVersion/ViaRewind) 4.2.1, [ViaAprilFools](https://github.com/ViaVersion/ViaAprilFools) 4.3.0, [CubeConverter](https://github.com/Oryxel/CubeConverter) |
| LGPL-3.0 | [MinecraftAuth](https://github.com/RaphiMC/MinecraftAuth) 5.0.3, [NetMinecraft](https://github.com/RaphiMC/NetMinecraft) 3.1.9 |
| MPL-2.0 | [libdatachannel-java](https://github.com/pschichtel/libdatachannel-java) 0.24.6.0 with [libdatachannel](https://github.com/paullouisageneau/libdatachannel) |
| Apache-2.0 | Netty 4.2, Netty's NetherNet transport (CloudburstMC), Log4j 2.26.1, Commons Lang 3.22.0, Commons IO 2.22.0, Guava 33.8.0, Gson 2.15.0, Error Prone's, J2ObjC's, JSR 305's and JSpecify's annotations, SnakeYAML 2.7, JCTools 4.0.7, jose4j 0.9.6, JJWT 0.13.0, lz4-java 1.16.0, ExpiringMap 0.5.10, FlatLaf 3.8 |
| MIT | ClassTransform, Reflect, MCPing, MCStructs, LambdaEvents, Commons and optconfig (Lenni0451), ViaVersion's NBT 5.4.2, Brigadier, SLF4J 2.0.18, semver4j 3.1.0, JSVG (weisj), Mocha, the SeedFinding libraries, the mclo.gs client, Mixin's and MixinExtras' classes |
| BSD-3-Clause | ASM, JLine and Jansi 4.7.1 |
| None stated | authlib 9.0.75, by Mojang: published at <https://libraries.minecraft.net>, without a licence of its own |

ViaProxy's licence and those of ViaBedrock, ViaLegacy and the others above oblige whoever passes them on to say where their source is: at the links above.

## The Java runtime

`/opt/java/openjdk` is Eclipse Temurin 25.0.5.1+2, cut down to the modules ViaProxy needs with its own `jlink`. It's licensed under GPL-2.0 with the Classpath Exception: see `/opt/java/openjdk/NOTICE`, and `/opt/java/openjdk/legal` for each module's own notices. Its source: <https://github.com/adoptium/jdk25u/tree/jdk-25.0.5.1+2>.

## The base

The rest is `gcr.io/distroless/cc-debian13`: glibc, libgcc and OpenSSL from Debian 13, each with its notice in `/usr/share/doc`.
