# What the translator's image carries

afkfleet's own part of the image, the keeper and the plugin, is licensed under GPL-3.0-or-later. Its source is `translator/` at the image's version in <https://github.com/noah-gabel/afkfleet>. The rest is other people's work, taken unchanged from where they publish it. This file is in the image as `/opt/translator/NOTICES.md`.

## ViaProxy

`/opt/translator/ViaProxy.jar` is ViaProxy's official release 3.5.1, licensed under GPL-3.0. Its source: <https://github.com/ViaVersion/ViaProxy/tree/v3.5.1>. The files in `/opt/translator/native` are five native libraries out of that jar, for the image's architecture: libdatachannel-java's, Netty's two, lz4-java's and JLine's.

The jar holds the licences it was published with, at its top level (`LICENSE_…`) and in `META-INF`. It bundles these libraries:

| License | What |
| --- | --- |
| GPL-3.0 | ViaProxy, [ViaBedrock](https://github.com/ViaVersionAddons/ViaBedrock) 0.0.33 (commit `a85ab109`), [ViaLegacy](https://github.com/ViaVersion/ViaLegacy) 3.1.0, [ViaVersion](https://github.com/ViaVersion/ViaVersion) 5.13.2, [ViaBackwards](https://github.com/ViaVersion/ViaBackwards) 5.13.2, [ViaRewind](https://github.com/ViaVersion/ViaRewind) 4.2.1, [ViaAprilFools](https://github.com/ViaVersion/ViaAprilFools) 4.3.0, [CubeConverter](https://github.com/Oryxel/CubeConverter) |
| LGPL-3.0 | [MinecraftAuth](https://github.com/RaphiMC/MinecraftAuth) 5.0.3, [NetMinecraft](https://github.com/RaphiMC/NetMinecraft) 3.1.9 |
| MPL-2.0 | [libdatachannel-java](https://github.com/opencollab-incubator/libdatachannel-java) 0.24.6.0, OpenCollab's version of it. Its native library has [libdatachannel](https://github.com/opencollab-incubator/libdatachannel/tree/1fe8a3886661d8a87036a1e90098dc765d201c7d) 0.24.6 and [libjuice](https://github.com/opencollab-incubator/libjuice/tree/67bfe8903b8d6a5dcf8d731271aec68257cb2872) built in |
| Apache-2.0 | Netty 4.2, Netty's NetherNet transport (CloudburstMC), Log4j 2.26.1, Commons Lang 3.22.0, Commons IO 2.22.0, Guava 33.8.0, Gson 2.15.0, Error Prone's, J2ObjC's, JSR 305's and JSpecify's annotations, SnakeYAML 2.7, JCTools 4.0.7, [fastutil](https://github.com/vigna/fastutil) 8.5.15 (inside ViaVersion), jose4j 0.9.6, JJWT 0.13.0, lz4-java 1.16.0, ExpiringMap 0.5.10, FlatLaf 3.8 |
| MIT | ClassTransform, Reflect, MCPing, MCStructs, LambdaEvents, Commons and optconfig (Lenni0451), ViaVersion's NBT 5.4.2, Brigadier, SLF4J 2.0.18, semver4j 3.1.0, JSVG (weisj), Mocha, the SeedFinding libraries, the mclo.gs client, Mixin's and MixinExtras' classes, and [plog](https://github.com/SergiusTheBest/plog), built into libdatachannel-java's native library |
| BSD-3-Clause | ASM, JLine and Jansi 4.7.1; and, built into libdatachannel-java's native library, [usrsctp](https://github.com/opencollab-incubator/usrsctp/tree/f59523824777adc027b602a49af66cc1e1cdff21) and [libsrtp](https://github.com/cisco/libsrtp) 2.8.0 |
| BSD-2-Clause | [LZ4](https://github.com/lz4/lz4)'s own library, built into lz4-java's native one |
| None stated | authlib 9.0.75, by Mojang: published at <https://libraries.minecraft.net>, without a licence of its own |

ViaProxy's licence and those of ViaBedrock, ViaLegacy and the others above oblige whoever passes them on to say where their source is: at the links above.

### Notices that go with the native libraries

These four are built into the native libraries, and each asks for its notice wherever the built library goes. The jar doesn't have them, so they stand here, word for word.

usrsctp:

```text
Copyright (c) 2015,  Randall Stewart and Michael Tuexen
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice,
  this list of conditions and the following disclaimer in the documentation
  and/or other materials provided with the distribution.

* Neither the name of usrsctp nor the names of its
  contributors may be used to endorse or promote products derived from
  this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

libsrtp:

```text
Copyright (c) 2001-2017 Cisco Systems, Inc.
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:

  Redistributions of source code must retain the above copyright
  notice, this list of conditions and the following disclaimer.

  Redistributions in binary form must reproduce the above
  copyright notice, this list of conditions and the following
  disclaimer in the documentation and/or other materials provided
  with the distribution.

  Neither the name of the Cisco Systems, Inc. nor the names of its
  contributors may be used to endorse or promote products derived
  from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
COPYRIGHT HOLDERS OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT,
INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT,
STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED
OF THE POSSIBILITY OF SUCH DAMAGE.
```

plog:

```text
MIT License

Copyright (c) 2022 Sergey Podobry

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

LZ4:

```text
LZ4 Library
Copyright (c) 2011-2020, Yann Collet
All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice, this
  list of conditions and the following disclaimer in the documentation and/or
  other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## The Java runtime

`/opt/java/openjdk` is Eclipse Temurin 25.0.5.1+2, cut down to the modules ViaProxy needs with its own `jlink`. It's licensed under GPL-2.0 with the Classpath Exception: see `/opt/java/openjdk/NOTICE`, and `/opt/java/openjdk/legal` for each module's own notices. Its source: <https://github.com/adoptium/jdk25u/tree/jdk-25.0.5.1+2>.

## The base

The rest is `gcr.io/distroless/cc-debian13`: glibc, libgcc and OpenSSL from Debian 13, each with its notice in `/usr/share/doc`.
