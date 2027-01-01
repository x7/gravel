import { Server, check, near, run, sleep, until } from './harness.mjs';
import { isBeta, isEarly, isFourth, isSixth } from './old_client.mjs';
import { OldBot, at, hold, stack, stand } from './old_bot.mjs';

const version = process.argv[2] ?? 'b1.8.1';
const beta = isBeta(version);
const early = isEarly(version);
const extra = Number(early && !isFourth(version));
const server = new Server(`beta ${version}`, 25770 + ['1.0', 'b1.8.1', 'b1.7.3', 'b1.6.6', 'b1.5_01', 'b1.4_01', 'b1.3_01', 'b1.2_01', 'b1.1_02', 'b1.0.2'].indexOf(version), {
    top: { version, gamemode: 'survival', difficulty: 'normal' }
});
server.speaks = version;
await server.start();
const alice = await new OldBot(server, 'Alice').join();
const bob = await new OldBot(server, 'Bob').join();

const pick = (first, other) => [other, first][Number(beta)];
const heard = (bot, from, name, matches) => bot.log.slice(from).filter(([known, data]) => known === name && matches(data));
const FOUND = /Found|Successfully|is there/i;
const is = async (x, y, z, block, meta = -1) => {
    return FOUND.test(await server.command(`testforblock ${x} ${y} ${z} ${block} ${meta}`, /block|There is|Found|not/i));
};

async function duel(z) {
    await stand(server, alice, 0.5, 4, z);
    await stand(server, bob, 0.5, 4, z + 2);
    await sleep(3300);
}

async function mend() {
    if(!early) {
        await server.command('effect Bob 6 1 5');
        return sleep(1200);
    }

    await hold(server, bob, 'golden_apple', stack(322));
    await bob.next('update_health', () => bob.use(-1, 255, -1, -1, stack(322)), data => data.health === 20);
    await sleep(1200);
}

const wounds = action => bob.next('update_health', action, data => data.health < 20);

const scenarios = [
    ['swords hit harder in beta, and falling hits stand out from 1.8 on', async () => {
        await duel(0.5);
        await hold(server, alice, 'diamond_sword', stack(276));
        const { health } = await wounds(() => alice.touch(bob.id, 1));
        check(health === pick(10 - extra, 13), `health ${health}`);
        await mend();
        const from = bob.log.length;
        await stand(server, alice, 0.5, 8, 0.5);
        for(const y of [7, 6, 5]) {
            alice.move(0.5, y, 0.5, false);
        }

        await bob.next('entity_status', () => alice.touch(bob.id, 1), data => data.entityStatus === 2);
        await sleep(100);
        check(heard(bob, from, 'animation', data => data.animation === 6).length === Number(!early), 'critical hit');
        await mend();
    }],
    ['running hits push twice as far in beta', async () => {
        await duel(4.5);
        alice.client.write('entity_action', { entityId: alice.id, actionId: 4 });
        await sleep(100);
        const { velocity } = await bob.next('entity_velocity', () => alice.touch(bob.id, 1), data => data.entityId === bob.id);
        near(velocity.z / 8000, pick(1.4, 0.9), 0.12, 'push');
    }],
    ['armor takes the hit for its whole strength', async () => {
        const from = bob.log.length;
        await server.command('replaceitem entity Bob slot.armor.chest diamond_chestplate');
        await server.command('replaceitem entity Bob slot.armor.legs diamond_leggings');
        await server.command('replaceitem entity Bob slot.armor.head diamond_helmet');
        await server.command('replaceitem entity Bob slot.armor.feet diamond_boots');
        await until(() => heard(bob, from, 'set_slot', ({ slot }) => slot === 8).length, 'boots');
        await duel(8.5);
        await hold(server, alice, 'diamond_sword', stack(276));
        const { item } = await bob.next('set_slot', () => alice.touch(bob.id, 1), ({ slot, item }) => slot === 6 && item.itemDamage > 0);
        check(item.itemDamage === pick(10 + extra, 1), `worn ${item.itemDamage}`);
        await server.command('clear Bob');
    }],
    ['cows want no wheat in beta', async () => {
        await stand(server, alice, 20.5, 4, 0.5);
        const cow = await alice.next('spawn_entity_living', () => server.command('summon Cow 20.5 4 2.5'));
        await hold(server, alice, 'wheat 5', stack(296, 5));
        const from = alice.log.length;
        alice.touch(cow.entityId);
        await sleep(300);
        const eaten = heard(alice, from, 'set_slot', ({ slot, item }) => slot === 36 && item.itemCount === 4).length > 0;
        check(eaten !== beta, `eaten ${eaten}`);
    }],
    ['endermen dodge arrows only after beta', async () => {
        await server.command('time set 18000');
        await stand(server, alice, 40.5, 4, 0.5);
        const { entityId } = await alice.next('spawn_entity_living', () => server.command('summon Enderman 48.5 4 8.5'));
        const from = alice.log.length;
        await server.command('summon Arrow 48.5 5.5 5.5 {Motion:[0.0,0.0,1.5]}');
        await sleep(700);
        const hurt = heard(alice, from, 'entity_status', data => data.entityId === entityId && data.entityStatus === 2).length;
        await server.command('kill @e[type=Enderman]');
        check(hurt === pick(1, 0), `hurt ${hurt}`);
    }],
    ['endermen burn by day only in beta', async () => {
        await server.command('time set 6000');
        await stand(server, alice, 60.5, 4, 0.5);
        const from = alice.log.length;
        for(const x of [64, 66, 68, 70]) {
            await server.command(`summon Enderman ${x}.5 4 6.5`);
        }

        const endermen = () => heard(alice, from, 'spawn_entity_living', ({ type }) => type === 58).map(([, { entityId }]) => entityId);
        const burning = ({ key, value }) => key === 0 && value & 1;
        const flames = () => heard(alice, from, 'entity_metadata', data => endermen().includes(data.entityId) && data.metadata.some(burning));
        const burns = await until(() => flames().length > 0, 'flames', pick(15000, 4500)).catch(() => false);
        await server.command('kill @e[type=Enderman]');
        check(burns === beta, `burns ${burns}`);
    }],
    ['boats survive a crash only in beta', async () => {
        await stand(server, alice, 80.5, 4, 0.5);
        await server.command('fill 83 4 0 83 12 8 stone');
        const { entityId } = await alice.next('spawn_entity', () => server.command('summon Boat 80.5 8 4.5 {Motion:[1.5,0.0,0.0]}'),
            data => data.type === 1);
        const from = alice.log.length;
        await sleep(1500);
        const gone = heard(alice, from, 'entity_destroy', ({ entityIds }) => entityIds.includes(entityId)).length > 0;
        check(gone !== beta, `gone ${gone}`);
    }],
    ['nobody drinks milk in beta', async () => {
        await stand(server, alice, 100.5, 4, 0.5);
        await hold(server, alice, 'milk_bucket', stack(335));
        alice.use(-1, 255, -1, -1, stack(335));
        await sleep(2200);
        const left = await server.command('clear Alice milk_bucket', /Removed|no items/i);
        check(/Removed 1 /.test(left) === beta, left);
    }],
    ['fences need ground in beta', async () => {
        await stand(server, alice, 100.5, 4, 0.5);
        await server.command('setblock 100 6 2 stone');
        await hold(server, alice, 'fence 5', stack(85, 5));
        alice.use(100, 6, 2, 4, stack(85, 5));
        await sleep(300);
        check(await is(99, 6, 2, 'air') === beta, 'fence in the air');
        await alice.next('block_change', () => alice.use(100, 3, 2, 1, stack(85, 5)), data => at(data, 100, 4, 2));
        if(isSixth(version)) {
            return;
        }

        await alice.next('block_change', () => alice.use(100, 4, 2, 1, stack(85, 5)), data => at(data, 100, 5, 2));
    }],
    ['stairs and shelves fall apart in beta', async () => {
        const falls = async (block, id) => {
            await server.command(`setblock 100 4 4 ${block}`);
            const from = alice.log.length;
            await server.command('setblock 100 4 4 air 0 destroy');
            await sleep(300);

            return heard(alice, from, 'spawn_item', ({ item }) => item.blockId === id).length > 0;
        };
        check(await falls('oak_stairs', pick(5, 53)), 'stairs');
        check(await falls('bookshelf', 340) !== beta, 'books');
        check(early || await falls('glass_pane', 102) === beta, 'pane');
    }],
    ['experience and creative items arrive', async () => {
        const told = await alice.next('experience', () => server.command('xp 5 Alice'));
        check(told.totalExperience === 5, JSON.stringify(told));
        check(!beta || told.points === 5 && told.level === 0, JSON.stringify(told));
        await server.command('difficulty peaceful');
        await server.command('gamemode 1 Alice');
        alice.client.write('set_creative_slot', { slot: 36, item: stack(41, 7) });
        await sleep(100);
        await alice.next('block_change', () => alice.use(98, 3, 3, 1, stack(41, 7)), data => at(data, 98, 4, 3) && data.type === 41);
        await server.command('gamemode 0 Alice');
    }],
    ['has nothing newer', async () => {
        const items = ['blaze_rod', 'nether_wart', 'enchanting_table', 'brewing_stand', 'mycelium', 'nether_brick', 'potion', 'ender_eye'];
        const mobs = ['Villager', 'Blaze', 'SnowMan', 'LavaSlime', 'MushroomCow', 'EnderDragon'];
        for(const line of beta ? [...items.map(item => `give Alice ${item}`), ...mobs.map(mob => `summon ${mob} 0 4 0`)] : []) {
            await server.command(line, /no item|There is no|unknown|not a mob/i);
        }
    }],
    ['two worn swords make one only since 1.0', async () => {
        await stand(server, alice, 0.5, 4, 60.5);
        await server.command('clear Alice');
        await server.command('give Alice diamond_sword 1 100');
        await server.command('give Alice diamond_sword 1 100');
        await sleep(300);
        const worn = stack(276, 1, 100);
        for(const [from, to] of [[36, 1], [37, 2]]) {
            check(await alice.click(from, worn), 'taking a sword');
            check(await alice.click(to), 'putting it down');
        }

        await sleep(200);
        check((alice.slots['0:0']?.blockId === 276) === !beta, JSON.stringify(alice.slots['0:0']));
        alice.close();
    }]
];

const NOT_IN_EARLY = /^(running hits|endermen|experience|nobody drinks)/;
const known = scenarios.filter(([name]) => !early || !NOT_IN_EARLY.test(name));
const failed = await run(`beta ${version}`, known);
const broken = [...alice.log, ...bob.log].filter(([name]) => name === 'error' || name === 'kick_disconnect');
check(broken.length === 0, JSON.stringify(broken));
alice.leave();
bob.leave();
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
