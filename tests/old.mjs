import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { gunzipSync, inflateSync } from 'node:zlib';
import protocol from 'minecraft-protocol';
import nbt from 'prismarine-nbt';
import { Server, check, near, run, sleep, until } from './harness.mjs';
import { OldBot, at, hold, speakLike, stack, stand } from './old_bot.mjs';

const REFUSED = /Unknown command|There is no|not a mob|cannot/i;

const version = process.argv[2] ?? '1.7.10';
const byName = version === '1.7.5';
const options = { top: { version, gamemode: 'survival' } };
const server = new Server(`old ${version}`, 25680 + byName, options);
speakLike(version);
await server.start();
const alice = await new OldBot(server, 'Alice').join();
const bob = await new OldBot(server, 'Bob').join();

function chunk(folder, x, z) {
    const region = readFileSync(join(server.folder, folder, 'region', `r.${x >> 5}.${z >> 5}.mca`));
    const start = (region.readUInt32BE(4 * ((x & 31) + (z & 31) * 32)) >> 8) * 4096;
    const data = inflateSync(region.subarray(start + 5, start + 4 + region.readUInt32BE(start)));

    return nbt.simplify(nbt.parseUncompressed(data)).Level;
}

const scenarios = [
    ['joins with chunks', async () => {
        await until(() => alice.last('map_chunk_bulk') ?? alice.last('map_chunk'), 'chunks');
        near(alice.pos.y, 4, 1, 'height');
        check(!alice.last('error'), 'no broken packets');
    }],
    ['lists its version and refuses others', async () => {
        const status = await protocol.ping({ host: '127.0.0.1', port: server.port, version: '1.7' });
        check(status.version.protocol === [5, 4][Number(byName)] && status.version.name.includes(version), JSON.stringify(status.version));
        const wrong = new OldBot(server, 'Carl', '1.8.8');
        const kick = await until(() => wrong.last('disconnect'), 'kick');
        check(kick.reason.includes(version), kick.reason);
    }],
    ['chat reaches others', async () => {
        const said = await bob.next('chat', () => alice.say('hi there'), data => data.message.includes('hi there'));
        check(said.message.includes('Alice'), said.message);
    }],
    ['digs and places blocks', async () => {
        await stand(server, alice, 4.5, 4, 4.5);
        const gone = data => at(data, 5, 3, 5) && data.type === 0;
        await bob.next('block_change', async () => {
            alice.dig(0, 5, 3, 5);
            await sleep(1100);
            alice.dig(2, 5, 3, 5);
        }, gone);
        await hold(server, alice, 'stone', stack(1));
        await bob.next('block_change', () => alice.use(5, 2, 5, 1, stack(1)), data => at(data, 5, 3, 5) && data.type === 1);
    }],
    ['crafts in the inventory', async () => {
        await hold(server, alice, 'log 1 1', stack(17, 1, 1));
        await alice.click(36, stack(17, 1, 1));
        await alice.next('set_slot', () => alice.click(1), ({ slot, item }) => slot === 0 && item.blockId === 5);
        check(alice.slots['0:0'].itemCount === 4 && alice.slots['0:0'].itemDamage === 1, 'four spruce planks');
        await alice.click(0, stack(5, 4, 1));
        await alice.click(37);
        alice.close();
    }],
    ['keeps things in a chest', async () => {
        await server.command('setblock 6 4 6 chest');
        await hold(server, alice, 'diamond 3', stack(264, 3));
        await alice.next('open_window', () => alice.use(6, 4, 6, 1, stack(264, 3)));
        await alice.click(54, stack(264, 3));
        await alice.click(0);
        alice.close();
        await bob.next('window_items', async () => {
            await stand(server, bob, 6.5, 4, 4.5);
            bob.use(6, 4, 6, 1);
        }, data => data.windowId > 0 && data.items[0].blockId === 264);
        bob.close();
    }],
    ['writes signs', async () => {
        await hold(server, alice, 'sign', stack(323));
        await alice.next('open_sign_entity', () => alice.use(4, 3, 7, 1, stack(323)));
        const lines = { text1: 'one', text2: '"two"', text3: '', text4: '{four}' };
        const seen = await bob.next('update_sign', () => {
            alice.client.write('update_sign', { location: { x: 4, y: 4, z: 7 }, ...lines });
        }, data => data.text1 === 'one');
        check(seen.text2 === '"two"' && seen.text4 === '{four}', JSON.stringify(seen));
    }],
    ['turns item frames in quarters', async () => {
        await server.command('setblock 3 4 6 stone');
        await hold(server, alice, 'item_frame', stack(389));
        const frame = await alice.next('spawn_entity', () => alice.use(3, 4, 6, 2, stack(389)), data => data.type === 71);
        await hold(server, alice, 'arrow', stack(262));
        const press = () => alice.client.write('use_entity', { target: frame.entityId, mouse: 0 });
        await alice.next('entity_metadata', press, data => data.metadata.some(({ key }) => key === 2));
        const turned = value => data => data.metadata.some(field => field.key === 3 && field.value === value);
        for(const turn of [1, 2, 3, 0, 1]) {
            await alice.next('entity_metadata', press, turned(turn));
        }
    }],
    ['hits hurt and push', async () => {
        await stand(server, alice, 10.5, 4, 10.5);
        await stand(server, bob, 10.5, 4, 12.5);
        await sleep(3200);
        const hit = () => alice.client.write('use_entity', { target: bob.id, mouse: 1 });
        const pushed = bob.next('entity_velocity', () => {}, data => data.entityId === bob.id && data.velocity.z > 0);
        const health = await bob.next('update_health', hit);
        check(health.health < 20, `health ${health.health}`);
        await pushed;
    }],
    ['eats melons', async () => {
        await server.command('effect Alice 17 5 100');
        await until(() => alice.last('update_health')?.food < 18, 'hunger', 9000);
        await server.command('effect Alice clear');
        const before = alice.last('update_health').food;
        await hold(server, alice, 'melon', stack(360));
        await alice.next('update_health', () => alice.use(-1, 255, -1, -1, stack(360)), data => data.food > before);
    }],
    ['enchants without lapis', async () => {
        await stand(server, alice, 4.5, 4, 10.5);
        await server.command('setblock 4 4 12 enchanting_table');
        await server.command('xp 30L Alice');
        await hold(server, alice, 'diamond_sword', stack(276));
        await alice.next('open_window', () => alice.use(4, 4, 12, 1, stack(276)));
        await alice.click(28, stack(276));
        const offered = alice.next('craft_progress_bar', () => {}, data => data.property === 0 && data.value > 0);
        await alice.click(0);
        await offered;
        const window = alice.window;
        await alice.next('set_slot', () => alice.client.write('enchant_item', { windowId: window, enchantment: 0 }),
            data => data.slot === 0 && data.item.nbtData?.value.ench);
        await alice.click(0, alice.slots[`${window}:0`]);
        await alice.click(28);
        alice.close();
    }],
    ['trades with villagers', async () => {
        const offer = '{buy:{id:388,Count:1,Damage:0},sell:{id:297,Count:3,Damage:0},uses:0,maxUses:7}';
        const villager = await alice.next('spawn_entity_living', () => {
            return server.command(`summon Villager 5.5 4 10.5 {NoAI:1,Offers:{Recipes:[${offer}]}}`);
        });
        await hold(server, alice, 'emerald', stack(388));
        const list = alice.next('custom_payload', () => {}, data => data.channel === 'MC|TrList');
        await alice.next('open_window', () => alice.client.write('use_entity', { target: villager.entityId, mouse: 0 }));
        await list;
        await alice.click(30, stack(388));
        await alice.click(0);
        check(await alice.click(2, stack(297, 3)), 'the bread is sold');
        check(await alice.click(31), 'the bread is kept');
        alice.close();
        await server.command('clear Alice 388', /no items to remove/);
        await server.command('clear Alice 297', /Removed 3 /);
    }],
    ['tames a wolf and places a head', async () => {
        await stand(server, alice, 13.5, 4, 4.5);
        await hold(server, alice, 'bone 64', stack(352));
        const wolf = await alice.next('spawn_entity_living', () => server.command('summon Wolf 13.5 4 6.5'));
        const mine = ({ entityId, metadata }) => {
            const owner = metadata.find(({ key }) => key === 17)?.value;
            return entityId === wolf.entityId && owner?.length > 0 && (owner === 'Alice') === byName;
        };
        await alice.next('entity_metadata', async () => {
            for(let idx = 0; idx < 40 && !alice.log.some(([name, data]) => name === 'entity_metadata' && mine(data)); idx++) {
                alice.touch(wolf.entityId);
                await sleep(100);
            }
        }, mine);
        await server.command('clear Alice');
        await server.command('give Alice skull 1 3 {SkullOwner:"Notch"}');
        const head = await alice.next('tile_entity_data', () => alice.use(12, 3, 5, 1, stack(397, 1, 3)), data => at(data, 12, 4, 5));
        const { ExtraType, Owner } = head.nbtData.value;
        check((ExtraType ?? Owner.value.Name).value === 'Notch', JSON.stringify(head.nbtData.value));
        check(Boolean(ExtraType) === byName, 'the right kind of owner');
    }],
    ['has nothing newer', async () => {
        for(const line of ['fill 0 9 0 1 9 1 stone', 'title Alice title "hi"', 'give Alice slime', 'summon Rabbit 0 5 0']) {
            await server.command(line, REFUSED);
        }

        await server.command('gamemode 1 Alice');
        alice.client.write('set_creative_slot', { slot: 40, item: stack(165) });
        alice.client.write('set_creative_slot', { slot: 41, item: stack(1) });
        await sleep(300);
        await server.command('clear Alice 1', /Removed 1 /);
        await server.command('gamemode 0 Alice');
    }],
    ['goes to the nether and back', async () => {
        await server.command('gamemode 1 Alice');
        const enter = async () => {
            const { x, y, z } = alice.pos;
            await server.command(`setblock ${[x, y, z].map(Math.floor).join(' ')} portal`);
        };
        await stand(server, alice, 20.5, 4, 20.5);
        const there = await alice.next('respawn', enter);
        check(there.dimension === -1, `dimension ${there.dimension}`);
        await until(() => alice.pos.y > 5, 'a place in the nether');
        check(!alice.last('error'), 'no broken packets');
        await server.command('gamemode 0 Alice');
    }],
    ['survives broken packets', async () => {
        const rude = new OldBot(server, 'Rude');
        await rude.join();
        for(let id = 0; id < 24; id++) {
            rude.client.writeRaw(Buffer.from([id, 255, 255, 255, 255, 127, 1, 2, 3]));
        }

        await sleep(300);
        rude.leave();
        const next = await new OldBot(server, 'Next').join();
        next.leave();
    }],
    ['saves worlds the old way', async () => {
        bob.leave();
        alice.leave();
        await sleep(300);
        check(await server.stop() === 0, 'clean stop');
        const { TileEntities, Entities } = chunk('world', 0, 0);
        const chest = TileEntities.find(({ id }) => id === 'Chest');
        check(chest.Items[0].id === 264, JSON.stringify(chest.Items));
        const sign = TileEntities.find(({ id }) => id === 'Sign');
        check(sign.Text1 === 'one' && sign.Text4 === '{four}', JSON.stringify(sign));
        const frame = Entities.find(({ id }) => id === 'ItemFrame');
        check([frame.Direction, frame.TileZ, frame.ItemRotation].join() === '2,6,1', JSON.stringify(frame));
        const wolf = Entities.find(({ id }) => id === 'Wolf');
        const people = ['world/playerdata', 'world/players'][Number(byName)];
        check(byName ? wolf.Owner === 'Alice' : wolf.OwnerUUID?.length === 36, JSON.stringify(wolf));
        check(existsSync(join(server.folder, people)) && existsSync(join(server.folder, 'world/level.dat')), people);
        check(!byName || existsSync(join(server.folder, people, 'Alice.dat')), 'Alice.dat');
        check(!byName || existsSync(join(server.folder, 'world/stats/Alice.json')), 'Alice.json');
        nbt.parseUncompressed(gunzipSync(readFileSync(join(server.folder, 'world/level.dat'))));
    }],
    ['reads them back', async () => {
        await server.start();
        const carol = new OldBot(server, 'Carol');
        const sign = await until(() => carol.last('update_sign'), 'the sign');
        await carol.join();
        check(sign.text2 === '"two"', JSON.stringify(sign));
        carol.leave();
        await sleep(200);
        await server.stop();
    }]
];

process.exit(await run(`old ${version}`, scenarios));
