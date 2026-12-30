import { createRequire } from 'node:module';
import { Server, check, run, sleep } from './harness.mjs';

const mc = createRequire(import.meta.url)('minecraft-protocol');
const BOTS = 60;
const server = new Server('load', 25631, { top: { 'max-players': 100, 'view-distance': 8 }, world: { generator: 'normal', seed: 'load', monsters: true, animals: true } });
await server.start();
const problems = [];

function join(idx) {
    const client = mc.createClient({ host: '127.0.0.1', port: server.port, username: `Load${idx}`, version: '1.8.9', auth: 'offline' });
    const angle = idx / BOTS * Math.PI * 2;
    client.on('position', pos => {
        client.spot ??= { x: pos.x, y: pos.y, z: pos.z };
        client.write('position_look', { ...client.spot, x: pos.x, y: pos.y, z: pos.z, yaw: 0, pitch: 0, onGround: false });
    });
    client.on('kick_disconnect', packet => problems.push(packet.reason));
    client.on('error', error => problems.push(error.message));
    client.walk = setInterval(() => {
        if(!client.spot) {
            return;
        }

        client.spot.x += Math.cos(angle) * 0.5;
        client.spot.z += Math.sin(angle) * 0.5;
        client.spot.y = Math.min(client.spot.y + 0.4, 120);
        client.write('position', { ...client.spot, onGround: false });
    }, 50);

    return client;
}

const clients = [];
const failed = await run('load', [
    [`${BOTS} players fly apart without lag`, async () => {
        await server.command('defaultgamemode creative');
        for(let idx = 0; idx < BOTS; idx++) {
            clients.push(join(idx));
            await sleep(60);
        }

        for(let round = 0; round < 6; round++) {
            await sleep(5000);
            const line = await server.command('tps', /TPS/);
            console.log(line);
            check(Number(/TPS ([\d.]+)/.exec(line)[1]) > 19, line);
        }

        check(!problems.length, `${problems.length} problems: ${problems.slice(0, 3)}`);
    }]
]);
clients.forEach(client => {
    clearInterval(client.walk);
    client.end();
});
const code = await server.stop();
console.log(server.lines.filter(line => /WARN|ERROR|panick/.test(line)).slice(0, 10).join('\n'));
process.exit(failed || code ? 1 : 0);
