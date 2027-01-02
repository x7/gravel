import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { gunzipSync, inflateSync } from 'node:zlib';
import protocol from 'minecraft-protocol';
import nbt from 'prismarine-nbt';
import { Server, check, near, run, sleep, until } from './harness.mjs';
import { PROTOCOLS, isAlpha, isBeta, isEarly, isFifth, isFive, isFourth, isOldest, isOne, isSecond, isThree, isTwo, pingOld } from './old_client.mjs';
import { OldBot, at, hold, loneChunk, speakLike, stack, stand } from './old_bot.mjs';

const REFUSED = /Unknown command|There is no|not a mob|cannot/i;

const VERSIONS = ['1.7.10', '1.7.5', '1.6.4', '1.6.2', '1.6.1', '1.5.2', '1.5.1', '1.4.7', '1.4.5', '1.4.3', '1.4.2', '1.3.2', '1.2.5', '1.2.3', '1.1', '1.0', 'b1.8.1', 'b1.7.3', 'b1.6.6', 'b1.5_01', 'b1.4_01', 'b1.3_01', 'b1.2_01', 'b1.1_02', 'b1.1_01', 'b1.0.2', 'a1.2.6'];
const version = process.argv[2] ?? '1.7.10';
const byName = version !== '1.7.10';
const ancient = Boolean(PROTOCOLS[version]);
const five = isFive(version);
const three = isThree(version);
const columns = isOne(version);
const UNKNOWN_IN_1_3 = ['turns item frames in quarters', 'places a head', 'fills a flower pot and turns a skull', 'renames in an anvil', 'edits a command block'];
const UNKNOWN_IN_1_2 = ['trades with villagers'];
const UNKNOWN_IN_BETA = ['enchants without lapis'];
const UNKNOWN_IN_EARLY = ['eats melons', 'hits in whole hearts'];
const WITHOUT_WINDOWS = ['crafts in the inventory', 'keeps things in a chest', 'writes signs', 'saves worlds the old way', 'reads them back'];
const options = { top: { version, gamemode: 'survival' } };
const server = new Server(`old ${version}`, 25680 + VERSIONS.indexOf(version), options);
server.speaks = ancient ? version : '1.7';
speakLike(version);
await server.start();
const alice = await new OldBot(server, 'Alice').join();
const bob = await new OldBot(server, 'Bob').join();

function chunk(folder, x, z) {
    if(isSecond(version)) {
        return loneChunk(server, folder, x, z);
    }

    const region = readFileSync(join(server.folder, folder, 'region', `r.${x >> 5}.${z >> 5}.${columns ? 'mcr' : 'mca'}`));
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
        const answer = await pingOld(server.port);
        const [, number, name, , online] = answer;
        const wanted = PROTOCOLS[version] ?? [5, 4][Number(byName)];
        const listed = Number(number) === wanted && name?.includes(version) && online === '2';
        check(three ? /^[^§]+§2§\d+$/.test(answer[0]) : listed, answer.join(' '));
        const status = ancient || await protocol.ping({ host: '127.0.0.1', port: server.port, version: '1.7' });
        check(ancient || status.version.protocol === wanted && status.version.name.includes(version), JSON.stringify(status));
        const other = version === '1.6.2' ? '1.6.4' : '1.6.2';
        const wrong = new OldBot(server, 'Carl', ancient ? other : '1.8.8');
        const kick = await until(() => wrong.last('disconnect') ?? wrong.last('kick_disconnect'), 'kick');
        const older = new OldBot(server, 'Cleo', other);
        await until(() => older.last('kick_disconnect')?.reason.includes(version), 'kick for an old game');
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
            await sleep(isSecond(version) ? 2200 : 1100);
            alice.dig(2, 5, 3, 5);
        }, gone);
        await hold(server, alice, 'stone', stack(1));
        await bob.next('block_change', () => alice.use(5, 2, 5, 1, stack(1)), data => at(data, 5, 3, 5) && data.type === 1);
    }],
    ['crafts in the inventory', async () => {
        await hold(server, alice, 'log 1 1', stack(17, 1, 1));
        await alice.click(36, stack(17, 1, 1));
        await alice.next('set_slot', () => alice.click(1), ({ slot, item }) => slot === 0 && item.blockId === 5);
        check(alice.slots['0:0'].itemCount === 4 && alice.slots['0:0'].itemDamage === Number(!(columns || version === '1.2.3')), 'four planks');
        await alice.click(0, alice.slots['0:0']);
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
        const [opened, wanted] = five || version === '1.6.1' ? ['block_change', data => at(data, 4, 4, 7)] : ['open_sign_entity'];
        await alice.next(opened, () => alice.use(4, 3, 7, 1, stack(323)), wanted);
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
    ['tames a wolf', async () => {
        await stand(server, alice, 13.5, 4, 4.5);
        await hold(server, alice, 'bone 64', stack(352));
        const wolf = await alice.next('spawn_entity_living', () => server.command('summon Wolf 13.5 4 6.5 {NoAI:1}'));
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
    }],
    ['places a head', async () => {
        await server.command('clear Alice');
        await server.command('give Alice skull 1 3 {SkullOwner:"Notch"}');
        const head = await alice.next('tile_entity_data', () => alice.use(12, 3, 5, 1, stack(397, 1, 3)), data => at(data, 12, 4, 5));
        const { ExtraType, Owner } = head.nbtData.value;
        check((ExtraType ?? Owner.value.Name).value === 'Notch', JSON.stringify(head.nbtData.value));
        check(Boolean(ExtraType) === byName, 'the right kind of owner');
    }],
    ['has nothing newer', async () => {
        const lines = ['fill 0 9 0 1 9 1 stone', 'title Alice title "hi"', 'give Alice slime', 'give Alice 165'];
        if(ancient) {
            lines.push('setblock 0 9 0 stone', 'summon Pig 0 5 0', 'give Alice 95:3', 'give Alice 175', 'give Alice packed_ice');
        }

        if(five) {
            lines.push('give Alice lead', 'give Alice hay_block', 'effect Alice 21 5', 'gamerule naturalRegeneration', 'spreadplayers 0 0 1 5 false Alice');
        }

        await server.command('op Alice');
        for(const line of lines) {
            await alice.next('chat', () => alice.say(`/${line}`), ({ message }) => REFUSED.test(message));
        }

        await server.command('deop Alice');
        if(isEarly(version)) {
            return;
        }

        await server.command('gamemode 1 Alice');
        alice.client.write('set_creative_slot', { slot: 40, item: stack(165) });
        alice.client.write('set_creative_slot', { slot: 41, item: stack(1) });
        await sleep(300);
        await server.command('clear Alice 1', /Removed 1 /);
        await server.command('gamemode 0 Alice');
    }],
    ['counts what the client asks for', async () => {
        if(!ancient) {
            return;
        }

        const MINED_WOOD = 0x500001;
        await server.command('clear Alice');
        await stand(server, alice, 0.5, 4, 0.5);
        const counted = ({ statistic }) => statistic === MINED_WOOD;
        await alice.next('statistics', () => server.command('summon Item 0.5 6 0.5 {Item:{id:17,Count:1b,Damage:0}}'), counted);
    }],
    ['hits in whole hearts', async () => {
        if(!five) {
            return;
        }

        await server.command('gamemode 0 Bob');
        await server.command('effect Bob 6 1 6');
        await stand(server, alice, 30.5, 4, 4.5);
        await stand(server, bob, 30.5, 4, 6.5);
        await hold(server, alice, 'diamond_sword', stack(276));
        await sleep(600);
        const { health } = await bob.next('update_health', () => alice.touch(bob.id, 1), data => data.health < 20);
        check(health === (isBeta(version) ? 10 : 13), `health ${health}`);
        await server.command('effect Bob 6 1 0');
        await until(() => bob.last('update_health').health >= Math.min(19, health + 6), 'six points back');
        await server.command('clear Alice');
    }],
    ['a falling boat breaks only since 1.7', async () => {
        await stand(server, alice, 2.5, 4, 24.5);
        const boat = await alice.next('spawn_entity', () => server.command('summon Boat 2.5 10 27.5'), data => data.type === 1);
        const from = alice.log.length;
        await sleep(1500);
        const gone = alice.log.slice(from).some(([name, data]) => name === 'entity_destroy' && data.entityIds.includes(boat.entityId));
        check(gone === !ancient, `gone ${gone}`);
    }],
    ['fills a flower pot and turns a skull', async () => {
        await stand(server, alice, 2.5, 4, 14.5);
        await server.command('setblock 2 4 16 flower_pot');
        await hold(server, alice, 'red_mushroom', stack(40));
        const [name, filled] = ancient
            ? ['block_change', data => at(data, 2, 4, 16) && data.metadata === 7]
            : ['tile_entity_data', data => at(data, 2, 4, 16) && Boolean(data.nbtData.value.Item)];
        await alice.next(name, () => alice.use(2, 4, 16, 1, stack(40)), filled);
        await hold(server, alice, 'skull', stack(397));
        const skull = data => at(data, 3, 4, 16);
        const { nbtData } = await alice.next('tile_entity_data', () => alice.use(3, 3, 16, 1, stack(397)), skull);
        check(nbtData.value.Rot.value === 0, `turned ${nbtData.value.Rot.value}`);
    }],
    ['renames in an anvil', async () => {
        await server.command('setblock 6 4 16 anvil');
        await server.command('xp 30L Alice');
        await stand(server, alice, 6.5, 4, 14.5);
        await hold(server, alice, 'diamond_sword', stack(276));
        await alice.next('open_window', () => alice.use(6, 4, 16, 1, stack(276)));
        await alice.click(30, stack(276));
        await alice.click(0);
        alice.client.write('custom_payload', { channel: 'MC|ItemName', data: Buffer.from('Bob') });
        await sleep(200);
        await alice.click(2, stack(276), 0, 1);
        alice.close();
        await sleep(200);
        const got = JSON.stringify(Object.values(alice.slots).filter(item => item.blockId === 276));
        check(got.includes('Bob'), got);
        await server.command('clear Alice');
    }],
    ['edits a command block', async () => {
        await server.command('gamemode 1 Alice');
        await hold(server, alice, 'command_block', stack(137));
        await alice.next('block_change', () => alice.use(4, 3, 16, 1, stack(137)), data => at(data, 4, 4, 16) && data.type === 137);
        await server.command('op Alice');
        const line = 'say from a block';
        const text = ancient
            ? Buffer.concat([Buffer.from([0, line.length]), Buffer.from(line, 'utf16le').swap16()])
            : Buffer.concat([Buffer.from([line.length]), Buffer.from(line)]);
        const spot = Buffer.alloc(12);
        [4, 4, 16].forEach((value, idx) => spot.writeInt32BE(value, idx * 4));
        const data = Buffer.concat(ancient ? [spot, text] : [Buffer.from([0]), spot, text]);
        alice.client.write('custom_payload', { channel: 'MC|AdvCdm', data });
        const power = () => server.command('setblock 4 5 16 redstone_block');
        await alice.next('chat', power, ({ message }) => message.includes('from a block'));
        await server.command('gamemode 0 Alice');
        await server.command('deop Alice');
    }],
    ['lights only the portals it knows', async () => {
        const build = async (x, width) => {
            const lines = [`setblock ${x} 4 40 obsidian`, `setblock ${x + width + 1} 4 40 obsidian`];
            for(let up = 0; up < 5; up++) {
                lines.push(`setblock ${x} ${4 + up} 40 obsidian`, `setblock ${x + width + 1} ${4 + up} 40 obsidian`);
            }

            for(let across = 1; across <= width; across++) {
                lines.push(`setblock ${x + across} 4 40 obsidian`, `setblock ${x + across} 8 40 obsidian`);
            }

            for(const line of [...lines, `setblock ${x + 1} 5 40 fire`]) {
                await server.command(line);
            }

            return server.command(`testforblock ${x + 1} 6 40 portal`, /block|There is|Found|not/i);
        };
        const isLit = answer => /Found|Successfully|is there/i.test(answer);
        await stand(server, alice, 6.5, 4, 35.5);
        check(isLit(await build(2, 2)), 'the usual portal lights');
        check(isLit(await build(10, 3)) === !ancient, 'a wide portal');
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
        await server.command('difficulty 1');
        await server.command('summon Creeper 16.5 4 16.5');
        bob.leave();
        alice.leave();
        await sleep(600);
        check(await server.stop() === 0, 'clean stop');
        const { TileEntities, Entities } = chunk('world', 0, 0);
        const chest = TileEntities.find(({ id }) => id === 'Chest');
        check(chest.Items[0].id === 264, JSON.stringify(chest.Items));
        const sign = TileEntities.find(({ id }) => id === 'Sign');
        check(sign.Text1 === 'one' && sign.Text4 === '{four}', JSON.stringify(sign));
        const frame = Entities.find(({ id }) => id === 'ItemFrame');
        check(three || [frame.Direction, frame.TileZ, frame.ItemRotation].join() === '2,6,1', JSON.stringify(frame));
        const nearby = [0, 1, 2, 3].flatMap(idx => chunk('world', idx % 2, idx >> 1).Entities);
        const wolf = nearby.find(({ id }) => id === 'Wolf');
        check(nearby.some(({ id }) => id === 'Creeper'), 'monsters stay when everyone leaves');
        const people = ['world/playerdata', 'world/players'][Number(byName)];
        check(isOldest(version) || (byName ? wolf.Owner === 'Alice' : wolf.OwnerUUID?.length === 36), JSON.stringify(wolf));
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

const unknown = [...isFourth(version) ? ['counts what the client asks for'] : [], ...isFifth(version) ? ['goes to the nether and back'] : [], ...three ? UNKNOWN_IN_1_3 : [], ...isTwo(version) ? UNKNOWN_IN_1_2 : [], ...isBeta(version) ? UNKNOWN_IN_BETA : [], ...isEarly(version) ? UNKNOWN_IN_EARLY : [], ...isOldest(version) ? ['tames a wolf'] : [], ...isAlpha(version) ? WITHOUT_WINDOWS : []];
const known = scenarios.filter(([name]) => !unknown.includes(name));
process.exit(await run(`old ${version}`, known));
