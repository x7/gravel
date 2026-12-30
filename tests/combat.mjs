import { Server, Vec3, check, near, run, sleep, until } from './harness.mjs';

const part = Number(process.argv[2] ?? -1);
const server = new Server(`combat${part}`, 25615 + part);
await server.start();
const alice = await server.bot('Alice');
const bob = await server.bot('Bob');
const velocities = [];
bob._client.on('entity_velocity', packet => {
    if(packet.entityId === bob.entity.id) {
        const { x, y, z } = packet.velocity;
        velocities.push([x, y, z].map(value => value / 8000));
    }
});

async function reset({ weapon, armor } = {}) {
    await server.command('clear Alice');
    await server.command('clear Bob');
    if(weapon) {
        await server.command(`give Alice ${weapon}`);
    }

    for(const id of armor ?? []) {
        await server.command(`give Bob ${id}`);
        await sleep(100);
        await bob.equip(id, { 298: 'head', 299: 'torso', 300: 'legs', 301: 'feet' }[298 + (id - 298) % 4]);
    }

    alice.setQuickBarSlot(0);
    await server.command('effect Alice clear');
    await server.command('effect Bob clear');
    await server.command('tp Alice 0 4 0');
    await server.command('tp Bob 0 4 2');
    await server.command('heal Bob');
    await sleep(600);
    velocities.length = 0;
}

const target = () => alice.players.Bob.entity;

async function hit() {
    const before = bob.health;
    alice.attack(target());
    await until(() => bob.health < before, 'damage', 2000);

    return before - bob.health;
}

await sleep(3000);
const scenarios = [
    ['a fist does one damage', async () => {
        await reset();
        near(await hit(), 1, 0.01, 'damage');
    }],
    ['a diamond sword does eight', async () => {
        await reset({ weapon: '276' });
        near(await hit(), 8, 0.01, 'damage');
    }],
    ['sharpness adds 1.25 per level', async () => {
        await reset({ weapon: '267' });
        await server.command('enchant Alice sharpness 4');
        near(await hit(), 12, 0.01, 'damage');
    }],
    ['full diamond armor takes off 80 percent', async () => {
        await reset({ weapon: '276', armor: [310, 311, 312, 313] });
        near(await hit(), 1.6, 0.01, 'damage');
    }],
    ['strength two follows the 1.8 formula', async () => {
        await reset();
        await server.command('effect Alice strength 30 1');
        near(await hit(), 3.6, 0.01, 'damage');
    }],
    ['half a second of protection after a hit', async () => {
        await reset({ weapon: '276' });
        const start = bob.health;
        for(let idx = 0; idx < 6; idx++) {
            alice.attack(target());
            await sleep(50);
        }

        await sleep(200);
        near(start - bob.health, 8, 0.01, 'only one hit counts');
    }],
    ['standing knockback matches vanilla', async () => {
        await reset();
        await hit();
        const [x, y, z] = velocities[0];
        near(x, 0, 0.01, 'sideways');
        near(y, 0.3608, 0.002, 'up');
        near(z, 0.4, 0.002, 'away');
    }],
    ['sprint hits push further', async () => {
        await reset();
        await alice.lookAt(new Vec3(0.5, 5, 10), true);
        alice.setControlState('sprint', true);
        alice.setControlState('forward', true);
        await sleep(100);
        await hit();
        alice.clearControlStates();
        const [, y, z] = velocities[0];
        near(z, 0.9, 0.05, 'away');
        near(y, 0.4608, 0.01, 'up');
    }],
    ['nobody hits from six blocks away', async () => {
        await reset();
        await server.command('tp Bob 0 4 7');
        await sleep(300);
        alice.attack(target());
        await sleep(400);
        check(bob.health === 20, 'was hit');
    }],
    ['blocking halves damage', async () => {
        await reset({ weapon: '276' });
        await server.command('give Bob 276');
        bob.setQuickBarSlot(0);
        await sleep(200);
        bob.activateItem();
        await sleep(200);
        near(await hit(), 4.5, 0.01, 'damage');
        bob.deactivateItem();
    }],
    ['critical hits do half more', async () => {
        await reset({ weapon: '276' });
        alice.setControlState('jump', true);
        await sleep(50);
        alice.setControlState('jump', false);
        await until(() => alice.entity.velocity.y < -0.15, 'falling');
        await sleep(60);
        near(await hit(), 12, 0.01, 'damage');
    }],
    ['a full bow shot hits', async () => {
        await reset({ weapon: '261' });
        await server.command('give Alice 262 5');
        await server.command('tp Bob 0 4 10');
        await sleep(300);
        await alice.lookAt(new Vec3(0.5, 5.6, 10.5), true);
        alice.activateItem();
        await sleep(1200);
        alice.deactivateItem();
        await until(() => bob.health < 20, 'arrow damage');
        const damage = 20 - bob.health;
        check(damage >= 6 && damage <= 11, `did ${damage}`);
        check(velocities.length > 0, 'pushed back');
    }],
    ['snowballs push without hurting', async () => {
        await reset({ weapon: '332 4' });
        await server.command('tp Bob 0 4 5');
        await sleep(300);
        await alice.lookAt(new Vec3(0.5, 5.4, 5.5), true);
        alice.activateItem();
        await until(() => velocities.length, 'knockback');
        check(bob.health === 20, 'no damage');
    }],
    ['fishing rods push', async () => {
        await reset({ weapon: '346' });
        await server.command('tp Bob 0 4 5');
        await sleep(300);
        await alice.lookAt(new Vec3(0.5, 5.4, 5.5), true);
        alice.activateItem();
        await until(() => velocities.length, 'knockback');
        alice.activateItem();
    }],
    ['golden apples give absorption', async () => {
        await reset();
        await server.command('give Bob 322');
        bob.setQuickBarSlot(0);
        await sleep(200);
        bob.activateItem();
        await until(() => Object.keys(bob.entity.effects ?? {}).length >= 2, 'effects', 4000);
        await sleep(200);
        const before = bob.health;
        alice.attack(target());
        await sleep(300);
        check(bob.health === before, 'absorption takes the hit');
    }],
    ['ender pearls teleport and cost five', async () => {
        await reset({ weapon: '368' });
        await server.command('heal Alice');
        await server.command('tp Bob 20 4 0');
        await alice.look(Math.PI, 0.3, true);
        await sleep(100);
        const from = alice.entity.position.clone();
        alice.activateItem();
        await until(() => alice.entity.position.distanceTo(from) > 8, 'teleport');
        await until(() => alice.health <= 15, 'five damage');
    }],
    ['a kill is announced and drops the armor', async () => {
        await reset({ weapon: '276', armor: [306, 307] });
        while(bob.health > 0 && !server.lines.some(line => line.includes('Bob was slain by Alice'))) {
            await server.command('tp Bob 0 4 2');
            await sleep(100);
            alice.attack(target());
            await sleep(500);
        }

        const isDrop = entity => /item/i.test(entity.name ?? '');
        await until(() => Object.values(alice.entities).some(isDrop) || alice.inventory.items().length > 1, 'drops');
    }],
    ['nobody was kicked', async () => {
        check(!alice.problems.length && !bob.problems.length, [...alice.problems, ...bob.problems].join(', '));
    }]
];
const wanted = scenarios.filter((_, idx) => part < 0 || idx === scenarios.length - 1 || idx % 2 === part);
const failed = await run('combat', wanted);

alice.quit();
bob.quit();
await sleep(200);
const code = await server.stop();
console.log(server.lines.filter(line => /WARN|ERROR|panick/.test(line) && !/Online mode/.test(line)).slice(0, 20).join('\n'));
process.exit(failed || code ? 1 : 0);
