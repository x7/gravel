import { randomBytes, randomInt } from 'node:crypto';
import { connect } from 'node:net';
import { Server, check, run, sleep } from './harness.mjs';

const server = new Server('fuzz', 25632, { top: { 'max-players': 100 }, world: { generator: 'normal' } });
await server.start();

const varint = value => {
    const bytes = [];
    let rest = value >>> 0;
    while(rest > 127) {
        bytes.push(rest & 127 | 128);
        rest >>>= 7;
    }

    return Buffer.from([...bytes, rest]);
};
const text = value => Buffer.concat([varint(Buffer.byteLength(value)), Buffer.from(value)]);
const frame = body => Buffer.concat([varint(body.length), body]);
const packed = body => frame(Buffer.concat([varint(0), body]));
const port = Buffer.from([server.port >> 8, server.port & 255]);
const handshake = next => frame(Buffer.concat([varint(0), varint(47), text('127.0.0.1'), port, varint(next)]));

function open() {
    const socket = connect(server.port, '127.0.0.1');
    socket.on('error', () => {});
    socket.resume();

    return socket;
}

const NUMBERS = [0, 1, -1, 36, 44, 45, 999, -999, 32767, -32768];
const pick = list => list[randomInt(list.length)];
const short = () => {
    const buf = Buffer.alloc(2);
    buf.writeInt16BE(pick(NUMBERS));

    return buf;
};
const double = () => {
    const buf = Buffer.alloc(8);
    buf.writeDoubleBE(pick([0, 1, NaN, Infinity, -Infinity, 1e300, -1e300, 3e7, 64.5]));

    return buf;
};
const item = () => pick([Buffer.from([255, 255]), Buffer.concat([short(), Buffer.from([randomInt(256)]), short(), Buffer.from([0])])]);

const SHAPES = [
    () => Buffer.concat([varint(0x04), double(), double(), double(), Buffer.from([1])]),
    () => Buffer.concat([varint(0x07), Buffer.from([randomInt(7)]), randomBytes(8), Buffer.from([randomInt(8)])]),
    () => Buffer.concat([varint(0x08), randomBytes(8), Buffer.from([pick([0, 1, 5, 6, 255])]), item(), randomBytes(3)]),
    () => Buffer.concat([varint(0x09), short()]),
    () => Buffer.concat([varint(0x0e), Buffer.from([0]), short(), Buffer.from([randomInt(256)]), short(), Buffer.from([randomInt(8)]), item()]),
    () => Buffer.concat([varint(0x10), short(), item()]),
    () => Buffer.concat([varint(0x11), Buffer.from([randomInt(256), randomInt(256)])]),
    () => Buffer.concat([varint(0x02), varint(randomInt(100)), varint(randomInt(4)), randomBytes(12)]),
    () => Buffer.concat([varint(0x01), text(pick(['/', '//', '/tp ~ ~ ~', '/me', '/msg', '\u00a7k', ' ', '/give @a 99999', '/tell a']))]),
    () => Buffer.concat([varint(0x14), text(pick(['/', '', '/g', '/gamemode ', '\u{1f600}'])), Buffer.from([0])]),
    () => Buffer.concat([varint(randomInt(0x1c)), randomBytes(randomInt(60))])
];

async function alive() {
    return /TPS/.test(await server.command('tps', /TPS/));
}

const failed = await run('fuzz', [
    ['raw garbage', async () => {
        for(let idx = 0; idx < 300; idx++) {
            const socket = open();
            socket.write(randomBytes(randomInt(1, 300)));
            setTimeout(() => socket.destroy(), 300);
            await sleep(5);
        }

        check(await alive(), 'still up');
    }],
    ['garbage after the handshake', async () => {
        for(let idx = 0; idx < 200; idx++) {
            const socket = open();
            socket.write(handshake(pick([1, 2, 3])));
            socket.write(frame(Buffer.concat([varint(randomInt(3)), randomBytes(randomInt(40))])));
            setTimeout(() => socket.destroy(), 300);
            await sleep(5);
        }

        check(await alive(), 'still up');
    }],
    ['odd packets from joined players', async () => {
        await server.command('defaultgamemode creative');
        for(let round = 0; round < 400; round++) {
            const socket = open();
            socket.write(Buffer.concat([handshake(2), frame(Buffer.concat([varint(0), text(`Fuzz${round}`)]))]));
            const sender = setInterval(() => socket.write(packed(pick(SHAPES)())), 8);
            setTimeout(() => {
                clearInterval(sender);
                socket.destroy();
            }, 1500);
            await sleep(60);
        }

        await sleep(1600);
        check(await alive(), 'still up');
    }]
]);
const code = await server.stop();
console.log(server.lines.filter(line => /ERROR|panick/.test(line)).slice(0, 10).join('\n'));
const joined = server.lines.filter(line => /joined the game/.test(line)).length;
const kicked = server.lines.filter(line => /Bad packet/.test(line)).length;
console.log(`${joined} joined, ${kicked} kicked for bad packets, exit ${code}`);
process.exit(failed || code ? 1 : 0);
