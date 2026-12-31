//! Made-up descriptions for this module's tests, in the forms the two sides
//! write them.

/// The server's address in [`ANSWER`].
pub(super) const SERVER: &str = "8.8.8.8";

/// A fingerprint of SHA-256's length.
pub(super) const FINGERPRINT: &str = "AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99";

/// An answer line for line as libdatachannel 0.24.6 writes one
/// (`Description::generateSdp`), with the identity the transport adds, one
/// address of the server's, and one it learned from outside.
pub(super) const ANSWER: &str = "v=0\r
o=rtc 3767197920 0 IN IP4 127.0.0.1\r
s=-\r
t=0 0\r
a=group:BUNDLE 0\r
a=msid-semantic:WMS *\r
a=ice-options:ice2,trickle\r
a=fingerprint:sha-256 AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99\r
a=identity:SERVERIDENTITY\r
m=application 19133 UDP/DTLS/SCTP webrtc-datachannel\r
c=IN IP4 8.8.8.8\r
a=mid:0\r
a=sendrecv\r
a=sctp-port:5000\r
a=max-message-size:262144\r
a=setup:active\r
a=ice-ufrag:WxYz\r
a=ice-pwd:zyxwvutsrqponmlkjihgfe\r
a=candidate:1 1 UDP 2122317823 8.8.8.8 19133 typ host\r
a=candidate:2 1 UDP 1686109951 8.8.4.4 40000 typ srflx raddr 10.0.0.5 rport 19133\r
a=end-of-candidates\r
";

/// The translator's address in [`OFFER`].
pub(super) const TRANSLATOR: &str = "172.30.9.3";

/// An offer as the translator writes it: libdatachannel's text with the
/// login's identity in it. libdatachannel names the best address in `m=` and
/// `c=` too.
pub(super) const OFFER: &str = "v=0\r
o=rtc 1181923068 0 IN IP4 127.0.0.1\r
s=-\r
t=0 0\r
a=group:BUNDLE 0\r
a=msid-semantic:WMS *\r
a=ice-options:ice2,trickle\r
a=fingerprint:sha-256 AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99\r
a=identity:LOGINTOKEN\r
m=application 47000 UDP/DTLS/SCTP webrtc-datachannel\r
c=IN IP4 172.30.9.3\r
a=mid:0\r
a=sendrecv\r
a=sctp-port:5000\r
a=max-message-size:262144\r
a=setup:actpass\r
a=ice-ufrag:AbCd\r
a=ice-pwd:abcdefghijklmnopqrstuv\r
a=candidate:1 1 UDP 2122317823 172.30.9.3 47000 typ host\r
a=end-of-candidates\r
";
