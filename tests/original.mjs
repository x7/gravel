import { connect } from 'node:net';
import { Server, check, run, sleep, until } from './harness.mjs';
import { isBeta, isEarly, isFifth, isFirst, isFourth, isOldest, isOne, isSecond, isThree, isTwo } from './old_client.mjs';
import { OldBot, hold, stack, stand } from './old_bot.mjs';

const VERSIONS = ['1.6.4', '1.2.5', '1.0', 'b1.8.1', 'b1.7.3', 'b1.5_01', 'b1.4_01', 'b1.3_01', 'b1.2_01', 'b1.1_02', 'b1.0.2', 'a1.2.6'];
const version = process.argv[2] ?? 'b1.5_01';
const [beta, early, fifth, fourth] = [isBeta, isEarly, isFifth, isFourth].map(matches => matches(version));
const server = new Server(`original ${version}`, 25840 + VERSIONS.indexOf(version), {
    top: { version, gamemode: 'survival', difficulty: 'normal', 'view-distance': 10 }
});
server.speaks = version;
await server.start();
const alice = await new OldBot(server, 'Alice').join();
const bob = await new OldBot(server, 'Bob').join();

const seen = (bot, from, name, matches = () => true) => bot.log.slice(from).filter(([known, data]) => known === name && matches(data)).map(([, data]) => data);
const lines = (bot, words) => seen(bot, 0, 'chat', ({ message }) => message.includes(words)).length;
const put = async (...blocks) => {
    blocks.forEach(block => server.process.stdin.write(`setblock ${block}\n`));
    await sleep(300);
};

async function slap(height) {
    const { x, y, z } = bob.pos;
    bob.move(x, y + height, z, height === 0);
    await sleep(60);
    const from = alice.log.length;
    bob.touch(alice.id, 1);
    await sleep(700);
    bob.move(x, y, z);
    await sleep(600);
    const before = seen(alice, 0, 'update_health').at(-1 - seen(alice, from, 'update_health').length)?.health ?? 20;

    return before - (seen(alice, from, 'update_health')[0]?.health ?? before);
}

async function shots(action, wait) {
    const from = alice.log.length;
    await action();
    await sleep(wait);

    return seen(alice, from, 'spawn_entity', ({ type }) => type === 60);
}

async function bites(kind, size, x, far) {
    const edge = Array.from({ length: size * 2 + 1 }, (_, idx) => idx - size);
    const ring = edge.flatMap(side => [[side, -size], [side, size], [-size, side], [size, side]]);
    await stand(server, alice, x + 0.5, 4, 0.5 + far);
    await put(...ring.map(([dx, dz]) => `${x + dx} 4 ${dz} fence`));
    await server.command('heal Alice');
    const from = alice.log.length;
    await server.command(`summon ${kind} ${x + 0.5} 4 0.5 {Size:3}`);
    await sleep(3000);

    return seen(alice, from, 'update_health', ({ health }) => health < 20).length > 0;
}

const is = async (x, y, z, block, meta = -1) => {
    return /Found|Successfully|is there/i.test(await server.command(`testforblock ${x} ${y} ${z} ${block} ${meta}`, /block|There is|Found|not/i));
};

const scenarios = [
    ['nobody is told about their own arrival', async () => {
        await until(() => lines(alice, 'joined the game') === 1, 'alice hears of bob');
        check(lines(bob, 'joined the game') === 0, 'bob hears of himself');
    }],
    ['a greeting may come in pieces', async () => {
        if(!isTwo(version)) {
            return;
        }

        const name = fourth ? Buffer.from('Carl') : Buffer.from('Carl', 'utf16le').swap16();
        const answers = [];
        const socket = connect(server.port, '127.0.0.1');
        socket.setNoDelay(true);
        socket.on('data', data => answers.push(...data));
        for(const piece of [[2], [0], [4, ...name]]) {
            socket.write(Buffer.from(piece));
            await sleep(80);
        }

        await sleep(200);
        socket.destroy();
        check(answers[0] === 2, `answered ${answers[0]}`);
    }],
    ['the console whispers', async () => {
        await server.command('tell Alice psst');
        await sleep(300);
        check(lines(alice, 'whispers psst') === Number(isTwo(version)), 'whisper');
        check(lines(alice, 'psst') === 1, 'heard');
    }],
    ['hits hurt as much as they did', async () => {
        await stand(server, alice, 0.5, 4, 0.5);
        await stand(server, bob, 2.5, 4, 0.5);
        clearInterval(bob.walking);
        await sleep(3000);
        const extra = Number(early && !fourth);
        const fist = await slap(0);
        check(fist === 1 + extra, `fist ${fist}`);
        if(beta) {
            check(await slap(1.2) === [1 + extra, 2][Number(!early)], 'fist in the air');
            await hold(server, bob, 'diamond_sword', stack(276));
            check(await slap(0) === 10 + extra, 'sword');
        }
    }],
    ['deaths are not told in beta', async () => {
        await server.command('kill Alice');
        await sleep(500);
        alice.client.write('client_command', { payload: 1, dimension: 0 });
        await sleep(600);
        check(lines(bob, 'Alice fell') + lines(bob, 'Alice died') === Number(!beta), 'death');
    }],
    ['levers on the floor lie either way', async () => {
        await stand(server, alice, 40.5, 4, 0.5);
        const from = alice.log.length;
        for(let idx = 0; idx < 14; idx++) {
            await hold(server, alice, 'lever', stack(69));
            alice.use(38 + idx % 5, 3, 1 + Math.floor(idx / 5), 1, stack(69));
            await sleep(80);
        }

        const ways = new Set(seen(alice, from, 'block_change', ({ type }) => type === 69).map(({ metadata }) => metadata));
        check(ways.has(5) && ways.has(6) === isTwo(version), `ways ${[...ways]}`);
    }],
    ['boats and carts start at the right height', async () => {
        await stand(server, alice, 60.5, 4, 0.5);
        await put('60 4 3 rail');
        await hold(server, alice, 'minecart', stack(328));
        const cart = await alice.next('spawn_entity', () => alice.use(60, 4, 3, 1, stack(328)));
        check(cart.y === 155, `cart ${cart.y}`);
        await stand(server, alice, 64.5, 4, 0.5);
        await hold(server, alice, 'boat', stack(333));
        alice.client.write('position_look', { x: 64.5, stance: 4, y: 5.62, z: 0.5, yaw: 0, pitch: 40, onGround: true });
        const boat = await alice.next('spawn_entity', () => alice.use(-1, 255, -1, 255, stack(333)));
        check(boat.y === (fifth ? 153 : 137), `boat ${boat.y}`);
    }],
    ['mobs show from afar', async () => {
        await stand(server, alice, 100.5, 4, 0.5);
        await sleep(1500);
        const from = alice.log.length;
        await server.command('summon Pig 210.5 4 0.5');
        await sleep(600);
        check(seen(alice, from, 'spawn_entity_living').length === Number(beta), 'pig');
    }],
    ['slimes outlive peace', async () => {
        await stand(server, alice, 0.5, 4, 60.5);
        const slime = await alice.next('spawn_entity_living', () => server.command('summon Slime 6.5 4 66.5 {Size:1}'));
        await server.command('difficulty peaceful');
        await sleep(600);
        const gone = seen(alice, 0, 'entity_destroy', ({ entityIds }) => entityIds.includes(slime.entityId)).length;
        check(gone === Number(!beta), `gone ${gone}`);
        await server.command('kill @e[type=Slime]');
        await server.command('difficulty normal');
    }],
    ['punches use what they did', async () => {
        await stand(server, alice, 200.5, 4, 0.5);
        await put('200 4 2 lever 5', '201 3 3 stone', '201 4 3 wooden_door 0', '201 5 3 wooden_door 8', '199 4 2 cake');
        const punch = async (...spot) => {
            alice.dig(0, ...spot);
            await sleep(100);
            alice.dig(1, ...spot);
            await sleep(200);
        };
        await punch(200, 4, 2);
        await punch(201, 4, 3);
        check(await is(200, 4, 2, 'lever', 13) === isThree(version), 'the lever');
        check(await is(201, 4, 3, 'wooden_door', 4) === isThree(version), 'the door');
        await server.command('effect Alice 17 3 250');
        await stand(server, bob, 201.5, 4, 0.5);
        await slap(0);
        await sleep(2500);
        await punch(199, 4, 2);
        check(isFirst(version) || await is(199, 4, 2, 'cake', 1), 'the cake');
    }],
    ['fire goes out when its block is punched', async () => {
        await stand(server, alice, 210.5, 4, 0.5);
        await put('210 3 2 netherrack', '210 4 2 fire');
        alice.dig(0, 210, 3, 2);
        alice.dig(1, 210, 3, 2);
        await sleep(300);
        check(await is(210, 4, 2, 'fire') === isSecond(version), 'the fire');
    }],
    ['monsters reach as far as they did', async () => {
        await server.command('time set 14000');
        check(!await bites('Slime', 2, 220, 3.9), 'a slime from 3.9 blocks');
        if(isOne(version)) {
            const far = !isOldest(version) || isSecond(version);
            check(await bites('Zombie', 1, 240, 1.85) === far, 'a zombie from 1.85 blocks');
            check(await bites('Zombie', 1, 260, 2.6) === isSecond(version), 'a zombie from 2.6 blocks');
        }

        await server.command('time set 1000');
    }],
    ['deep pools fill up again', async () => {
        await stand(server, alice, 20.5, 4, 40.5);
        const pool = Array.from({ length: 18 }, (_, idx) => `${20 + idx % 3} ${2 + Math.floor(idx / 9)} ${44 + Math.floor(idx / 3) % 3} water`);
        await put(...pool);
        await put('21 2 45 stone');
        await put('21 2 45 air');
        await sleep(1500);
        check(await is(21, 2, 45, 'water', 0), 'spring');
    }],
    ['water falls at its own level', async () => {
        await stand(server, alice, 40.5, 4, 40.5);
        await put('40 7 44 stone', '41 7 44 stone', '42 7 44 stone', '40 8 43 stone', '41 8 43 stone', '42 8 43 stone', '40 8 45 stone', '41 8 45 stone', '42 8 45 stone', '39 8 44 stone', '40 8 44 water');
        await sleep(2600);
        check(await is(43, 6, 44, 'water', 11) || await is(43, 6, 44, 'flowing_water', 11), 'level');
    }],
    ['water washes small things away', async () => {
        const things = ['unpowered_repeater', ...version === '1.6.4' ? ['skull 1', 'flower_pot', 'unpowered_comparator'] : []];
        for(const [idx, thing] of things.entries()) {
            const x = 60 + idx * 20;
            await stand(server, alice, x + 0.5, 4, 40.5);
            await put(`${x} 4 44 ${thing}`, `${x + 1} 4 44 water`);
            await sleep(1000);
            check(!await is(x, 4, 44, thing.split(' ')[0]), thing);
        }
    }],
    ['arrows fly as far as they did', async () => {
        if(!early) {
            return;
        }

        await put('140 29 40 stone');
        await stand(server, alice, 140.5, 30, 40.5);
        await hold(server, alice, 'bow', stack(261));
        await server.command('give Alice arrow 1');
        await sleep(200);
        const from = alice.log.length;
        const arrow = await alice.next('spawn_entity', () => alice.use(-1, 255, -1, -1, stack(261)), ({ type }) => type === 60);
        await sleep(3500);
        let z = arrow.z;
        for(const [name, data] of alice.log.slice(from).filter(([, data]) => data?.entityId === arrow.entityId)) {
            z = name === 'entity_teleport' ? data.z : z + (/move/.test(name) ? data.dZ ?? 0 : 0);
        }

        const far = z / 32 - 40.5;
        check(far > 47 && far < 62, `flew ${far}`);
    }],
    ['skeletons aim', async () => {
        await server.command('time set 18000');
        await stand(server, alice, 0.5, 4, 100.5);
        const arrows = await shots(() => server.command('summon Skeleton 0.5 4 109.5'), 4500);
        const starts = [...new Set(arrows.map(({ y }) => y))].join();
        check(starts === (early ? '218' : '173'), `starts ${starts}`);
    }]
];

const failed = await run(`original ${version}`, scenarios);
const broken = alice.log.filter(([name]) => name === 'error' || name === 'kick_disconnect');
check(broken.length === 0, JSON.stringify(broken));
alice.leave();
bob.leave();
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
