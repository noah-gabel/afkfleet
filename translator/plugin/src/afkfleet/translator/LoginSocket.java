package afkfleet.translator;

import java.net.InetSocketAddress;
import java.time.Duration;
import java.util.concurrent.TimeUnit;

import io.netty.bootstrap.ServerBootstrap;
import io.netty.buffer.ByteBuf;
import io.netty.channel.Channel;
import io.netty.channel.ChannelFutureListener;
import io.netty.channel.ChannelHandlerContext;
import io.netty.channel.ChannelInboundHandlerAdapter;
import io.netty.channel.ChannelInitializer;
import io.netty.channel.ChannelOption;
import io.netty.channel.EventLoopGroup;
import io.netty.channel.FixedRecvByteBufAllocator;
import io.netty.channel.nio.NioEventLoopGroup;
import io.netty.channel.socket.SocketChannel;
import io.netty.channel.socket.nio.NioServerSocketChannel;
import io.netty.util.ReferenceCountUtil;
import io.netty.util.concurrent.DefaultThreadFactory;

/**
 * Where the agent hands over a bot's login before the bot connects (../protocol/README.md, A). Only the agent can
 * reach it: the translator's network holds the two of them alone (ADR-0070).
 */
final class LoginSocket {
    private static final int MOST = 8;
    private static final int AT_ONCE = 4096;

    private final Waiting waiting;
    private final Duration patience;
    /** All of this happens on one thread, so the count needs no lock. */
    private final EventLoopGroup thread = new NioEventLoopGroup(1, new DefaultThreadFactory("logins", true));
    private int open;

    /** @param patience how long one connection may take in all */
    LoginSocket(final Waiting waiting, final Duration patience) {
        this.waiting = waiting;
        this.patience = patience;
    }

    /** Listens, and answers where. */
    InetSocketAddress listen(final InetSocketAddress at) {
        final Channel channel = new ServerBootstrap().group(this.thread).channel(NioServerSocketChannel.class)
                .childOption(ChannelOption.RCVBUF_ALLOCATOR, new FixedRecvByteBufAllocator(AT_ONCE))
                .childHandler(new ChannelInitializer<SocketChannel>() {
                    @Override
                    protected void initChannel(final SocketChannel channel) {
                        channel.pipeline().addLast(new Conversation());
                    }
                })
                .bind(at).syncUninterruptibly().channel();
        return (InetSocketAddress) channel.localAddress();
    }

    /** One connection: a message, a byte, the end. No fault of it is written down: it could name what it failed at. */
    private final class Conversation extends ChannelInboundHandlerAdapter {
        private Message message = new Message();

        @Override
        public void channelActive(final ChannelHandlerContext context) {
            LoginSocket.this.open++;
            if (LoginSocket.this.open > MOST) {
                this.answer(context, Answer.FULL);
                return;
            }
            final var end = context.executor().schedule(() -> context.close(), LoginSocket.this.patience.toNanos(), TimeUnit.NANOSECONDS);
            context.channel().closeFuture().addListener(closed -> end.cancel(false));
        }

        @Override
        public void channelRead(final ChannelHandlerContext context, final Object came) {
            try {
                if (this.message != null) { // what comes behind the answer is let go unread
                    this.message.take((ByteBuf) came);
                    if (this.message.isWhole()) {
                        this.answer(context, this.hand(context));
                    }
                }
            } catch (final Refused refused) {
                this.answer(context, refused.answer);
            } catch (final Throwable fault) {
                context.close();
            } finally {
                ReferenceCountUtil.release(came);
            }
        }

        private Answer hand(final ChannelHandlerContext context) throws Refused {
            final Answer answer = LoginSocket.this.waiting.add(this.message.login(((InetSocketAddress) context.channel().remoteAddress()).getAddress()));
            if (answer == Answer.TAKEN) {
                context.executor().schedule(LoginSocket.this.waiting::sweep, Waiting.LIFE, TimeUnit.NANOSECONDS);
            }
            return answer;
        }

        /**
         * Says the byte and that nothing more comes. The connection is closed once the other side closes it or its
         * time is over: closed at once, with something of the other side's still unread, it would be reset, and the
         * byte could be lost with it.
         */
        private void answer(final ChannelHandlerContext context, final Answer answer) {
            this.forget();
            if (answer != Answer.TAKEN) {
                Say.REFUSED.say();
            }
            context.writeAndFlush(context.alloc().buffer(1).writeByte(answer.number)).addListener(answer == Answer.FULL
                    ? ChannelFutureListener.CLOSE
                    : said -> ((SocketChannel) context.channel()).shutdownOutput());
        }

        private void forget() {
            if (this.message != null) {
                this.message.wipe();
                this.message = null;
            }
        }

        @Override
        public void channelInactive(final ChannelHandlerContext context) {
            LoginSocket.this.open--;
            this.forget();
        }

        @Override
        public void exceptionCaught(final ChannelHandlerContext context, final Throwable fault) {
            context.close();
        }
    }
}
