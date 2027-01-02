import { Server, check, run, sleep, until } from './harness.mjs';
import { isFirst } from './old_client.mjs';
import { OldBot, hold, stack, stand } from './old_bot.mjs';

const version = process.argv[2] ?? 'b1.1_02';
const first = isFirst(version);
const server = new Server(`crude ${version}`, 25902 + ['b1.2_01', 'b1.1_02', 'b1.0.2'].indexOf(version), {
    top: { version, gamemode: 'survival', difficulty: 'normal' }
});
server.speaks = version;
await server.start();
const alice = await new OldBot(server, 'Alice').join();
const bob = await new OldBot(server, 'Bob').join();

const FLAMES = 1;
const CROUCHED = 2;
const SIGNALS = { [FLAMES]: 102, [CROUCHED]: 104 };
const seen = (from, name, matches = () => true) => alice.log.slice(from).filter(([known, data]) => known === name && matches(data)).map(([, data]) => data);

function shows(from, id, state) {
    const on = ({ key, value }) => key === 0 && (value & state) > 0;
    const known = first
        ? seen(from, 'animation', data => data.entityId === id && data.animation === SIGNALS[state])
        : seen(from, 'entity_metadata', data => data.entityId === id && data.metadata.some(on));

    return known.length > 0;
}

const summon = (kind, type, x, z) => alice.next('spawn_entity_living', () => server.command(`summon ${kind} ${x} 4 ${z}`), data => data.type === type);

const scenarios = [
    ['dyes, cake and lapis are not there yet', async () => {
        for(const item of ['dye', 'cake', 'sugar', 'bone', 'lapis_ore', 'sandstone', 'noteblock', 'dispenser']) {
            const answer = await server.command(`give Alice ${item}`, /./);
            check(/no item|There is no|unknown/i.test(answer) === first, `${item}: ${answer}`);
        }

        const answer = await server.command('summon Squid 0 4 0', /./);
        check(/There is no/i.test(answer) === first, answer);
        await server.command('kill @e[type=Squid]', /./);
    }],
    ['others see crouching', async () => {
        await stand(server, alice, 10.5, 4, 0.5);
        await stand(server, bob, 12.5, 4, 0.5);
        const from = alice.log.length;
        bob.crouch(true);
        await until(() => shows(from, bob.id, CROUCHED), 'crouching');
        bob.crouch(false);
        await sleep(300);
        check(!first || seen(from, 'animation', data => data.entityId === bob.id && data.animation === 105).length > 0, 'standing up');
    }],
    ['others see riding', async () => {
        await stand(server, alice, 15.5, 4, 0.5);
        await stand(server, bob, 17.5, 4, 0.5);
        const cart = await alice.next('spawn_entity', () => server.command('summon MinecartRideable 16.5 4 2.5'));
        for(const signal of [100, 101]) {
            const from = alice.log.length;
            await alice.next('attach_entity', () => bob.touch(cart.entityId), data => data.entityId === bob.id);
            await sleep(300);
            const told = seen(from, 'animation', data => data.entityId === bob.id && data.animation === signal);
            check(told.length > 0 === first, `${signal}: ${told.length}`);
        }

        await server.command('kill @e[type=MinecartRideable]');
    }],
    ['others see flames', async () => {
        await stand(server, alice, 20.5, 4, 0.5);
        await server.command('setblock 22 4 2 lava');
        const from = alice.log.length;
        const cow = await summon('Cow', 92, 22.5, 2.5);
        await until(() => shows(from, cow.entityId, FLAMES), 'flames');
        await server.command('setblock 22 4 2 air');
        await server.command('kill @e[type=Cow]');
    }],
    ['only a hit puts the saddle on', async () => {
        await stand(server, alice, 50.5, 4, 0.5);
        const pig = await summon('Pig', 90, 50.5, 2.5);
        await hold(server, alice, 'saddle', stack(329));
        alice.touch(pig.entityId);
        await sleep(300);
        check((alice.slots['0:36']?.blockId === 329) === first, JSON.stringify(alice.slots['0:36']));
        await server.command('kill @e[type=Pig]');
    }],
    ['beta 1.1 refuses the click on a very worn tool and moves it anyway', async () => {
        await stand(server, alice, 60.5, 4, 0.5);
        await hold(server, alice, 'diamond_pickaxe 1 1200', stack(278));
        const held = alice.slots['0:36'];
        check(held.itemDamage === (first ? 1200 << 24 >> 24 : 1200), JSON.stringify(held));
        const accepted = await alice.click(36, held);
        check(accepted === !first, `the click: ${accepted}`);
        if(first) {
            alice.client.write('transaction', { windowId: 0, action: alice.clicks, accepted: true });
        }

        check(await alice.click(37), 'putting it down');
        const answer = await server.command('testfor Alice {Inventory:[{Slot:1b,Damage:1200s}]}', /Found|not|match/i);
        check(/Found/.test(answer), answer);
        alice.close();
    }],
    ['monsters stay for half a minute', async () => {
        await stand(server, alice, 60.5, 4, 20.5);
        await server.command('time set 18000');
        const from = alice.log.length;
        for(let idx = 0; idx < 40; idx++) {
            server.process.stdin.write(`summon Creeper ${100 + idx % 8} 4 ${20 + Math.floor(idx / 8)}\n`);
        }

        const came = () => seen(from, 'spawn_entity_living', data => data.type === 50);
        await until(() => came().length === 40, 'the creepers');
        await sleep(20000);
        const ids = came().map(({ entityId }) => entityId);
        const gone = seen(from, 'entity_destroy', ({ entityIds }) => ids.includes(entityIds[0]));
        check(gone.length === 0, `${gone.length} creepers vanished`);
    }],
    ['a creeper swells before it blows up', async () => {
        await stand(server, alice, 30.5, 4, 0.5);
        const from = alice.log.length;
        const creeper = await summon('Creeper', 50, 32.5, 0.5);
        const lit = ({ key, value }) => key === 16 && value === 1;
        const swells = () => first
            ? seen(from, 'entity_status', data => data.entityId === creeper.entityId && data.entityStatus === 4)
            : seen(from, 'entity_metadata', data => data.entityId === creeper.entityId && data.metadata.some(lit));
        await until(() => swells().length > 0, 'the fuse');
        await until(() => seen(from, 'explosion').length > 0, 'the explosion');
    }]
];

const failed = await run(`crude ${version}`, scenarios);
const broken = alice.log.filter(([name]) => name === 'error' || name === 'kick_disconnect');
check(broken.length === 0, JSON.stringify(broken));
alice.leave();
bob.leave();
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
