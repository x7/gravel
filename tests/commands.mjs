import { readFileSync } from 'node:fs';
import { Server, Vec3, check, run, sleep, until } from './harness.mjs';

const server = new Server('commands', 25650);
await server.start();
const alice = await server.bot('Alice');
const bob = await server.bot('Bob');
const chat = [];
const seen = { objective: [], score: [], display: [], team: [], stats: [], title: [] };
alice.on('message', message => chat.push(message.toString()));
const names = { scoreboard_objective: 'objective', scoreboard_score: 'score', scoreboard_display_objective: 'display', scoreboard_team: 'team', statistics: 'stats', title: 'title' };
Object.entries(names).forEach(([packet, key]) => alice._client.on(packet, data => seen[key].push(data)));
const run_ = (line, answer) => server.command(line, answer);
const block = (x, y, z) => alice.blockAt(new Vec3(x, y, z));

await run_('tp Alice 0 4 0');
await run_('tp Bob 3 4 0');
const scenarios = [
    ['selectors filter by range, name, type, count and mode', async () => {
        await run_('gamemode survival @a');
        await run_('testfor @a[r=2,x=0,y=4,z=0]', /Found Alice/);
        await run_('testfor @a[name=!Alice]', /Found Bob/);
        await run_('testfor @a[c=1,x=3,y=4,z=0]', /Found Bob/);
        await run_('testfor @a[c=-1,x=3,y=4,z=0]', /Found Alice/);
        await run_('gamemode creative Bob');
        await run_('testfor @a[m=1]', /Found Bob/);
        await run_('summon Pig 5 4 5');
        await run_('testfor @e[type=Pig]', /Found/);
        await run_('testfor @e[dx=2,dy=3,dz=2,x=4,y=4,z=4]', /Found Pig/);
        await run_('testfor @a[r=x]', /not a valid number/);
        await run_('kill @e[type=Pig]', /Killed/);
    }],
    ['setblock, fill, clone and their tests', async () => {
        await run_('fill 10 4 10 12 6 12 stone', /Filled 27/);
        await run_('fill 10 4 10 12 6 12 glass 0 hollow', /Filled/);
        await until(() => block(10, 4, 10)?.name === 'glass' && block(11, 5, 11)?.name === 'air', 'a hollow box');
        await run_('clone 10 4 10 12 6 12 14 4 10', /Copied/);
        await run_('testforblocks 10 4 10 12 6 12 14 4 10', /All 27 blocks match/);
        await run_('testforblock 14 4 10 glass', /Found the block/);
        await run_('testforblock 14 4 10 stone', /does not match/);
        await run_('fill 10 4 10 16 6 12 air 0 replace glass', /Filled/);
        await run_('setblock 10 4 10 chest 2 replace {Items:[{Slot:4b,id:"minecraft:apple",Count:7b}]}', /Placed/);
        await run_('testforblock 10 4 10 chest -1 {Items:[{id:"minecraft:apple",Count:7b}]}', /Found the block/);
        await run_('blockdata 10 4 10 {CustomName:"Loot"}', /Changed/);
        await run_('replaceitem block 10 4 10 slot.container.4 bread 3', /Replaced/);
        await run_('testforblock 10 4 10 chest -1 {CustomName:"Loot",Items:[{id:"minecraft:bread"}]}', /Found the block/);
    }],
    ['data tags on items and entities', async () => {
        await run_('clear Alice');
        await run_('give Alice diamond_sword 1 0 {display:{Name:"Blade"},ench:[{id:16,lvl:5}]}', /Gave/);
        await until(() => alice.inventory.items().some(item => item.customName === 'Blade'), 'the sword');
        await run_('testfor Alice {Inventory:[{id:"minecraft:diamond_sword"}]}', /Found/);
        await run_('summon Zombie 5 4 5 {CustomName:"Bruce",CustomNameVisible:1b,NoAI:1b,Equipment:[{id:"minecraft:iron_sword"}]}', /Summoned/);
        await run_('testfor @e[type=Zombie,name=Bruce]', /Found/);
        await run_('entitydata @e[type=Zombie] {CustomName:"Wayne"}', /Changed/);
        await run_('testfor @e[name=Wayne]', /Found/);
        await run_('entitydata @e[type=Zombie] {CustomName:"Wayne"}', /did not change/);
        await run_('summon Pig 5 4 5 {broken', /data tag is broken/);
        await run_('kill @e[type=Zombie]');
    }],
    ['the scoreboard counts, shows and compares', async () => {
        await run_('scoreboard objectives add points dummy &aPoints', /Added/);
        await run_('scoreboard objectives add deaths deathCount', /Added/);
        await run_('scoreboard objectives setdisplay sidebar points', /Changed/);
        await until(() => seen.display.some(packet => packet.position === 1 && packet.name === 'points'), 'the sidebar');
        await run_('scoreboard players set Alice points 5', /is now 5/);
        await run_('scoreboard players add @a points 2', /Changed points of 2/);
        await until(() => seen.score.some(packet => packet.itemName === 'Alice' && packet.value === 7), 'the score');
        await run_('scoreboard players operation Bob points += Alice points', /Changed/);
        await run_('scoreboard players test Bob points 9 9', /in range/);
        await run_('testfor @a[score_points_min=8]', /Found Bob/);
        await run_('gamemode survival Bob');
        await run_('kill Bob');
        await run_('scoreboard players test Bob deaths 1 1', /in range/);
        await run_('scoreboard players reset Bob', /Reset/);
        await run_('scoreboard players test Bob deaths 1', /not in that range/);
    }],
    ['teams color names and stop friendly fire', async () => {
        await run_('scoreboard teams add red', /Added/);
        await run_('scoreboard teams option red color red', /Set/);
        await run_('scoreboard teams option red friendlyfire false', /Set/);
        await run_('scoreboard teams join red Alice Bob', /Added Alice, Bob/);
        await until(() => seen.team.some(packet => packet.mode === 3 && packet.players.includes('Bob')), 'the team');
        await run_('testfor @a[team=red]', /Found 2/);
        chat.length = 0;
        alice.chat('hello');
        await until(() => chat.some(line => line.includes('<Alice> hello')), 'the chat line');
        await run_('scoreboard teams remove red', /Removed/);
    }],
    ['execute, tellraw, titles and triggers', async () => {
        await run_('execute Alice ~ ~5 ~ setblock ~ ~ ~ stone');
        await until(() => block(0, 9, 0)?.name === 'stone', 'the block above');
        await run_('execute @a ~ ~ ~ detect ~ ~5 ~ stone 0 setblock ~ ~5 ~ dirt');
        await until(() => block(0, 9, 0)?.name === 'dirt', 'the detected block');
        await run_('tellraw Alice {"text":"Hi ","extra":[{"selector":"@p[name=Bob]"},{"score":{"name":"Alice","objective":"points"}}]}');
        await until(() => chat.some(line => line === 'Hi Bob7'), 'the resolved text');
        await run_('title Alice title {"text":"Go"}');
        await until(() => seen.title.some(packet => packet.action === 0 && packet.text.includes('Go')), 'the title');
        await run_('scoreboard objectives add votes trigger', /Added/);
        await run_('scoreboard players enable Alice votes', /Enabled/);
        chat.length = 0;
        alice.chat('/trigger votes add 4');
        await until(() => chat.some(line => line.includes('votes is now 4')), 'the trigger');
        alice.chat('/trigger votes add 4');
        await until(() => chat.some(line => line.includes('can not use the trigger')), 'the lock');
    }],
    ['command blocks run when powered', async () => {
        await run_('setblock 20 4 20 command_block 0 replace {Command:"setblock ~ ~2 ~ gold_block"}', /Placed/);
        await run_('setblock 21 4 20 redstone_block');
        await run_('testforblock 20 4 20 command_block -1 {powered:1b}', /Found the block/);
        await until(async () => (await run_('testforblock 20 6 20 gold_block', /Found the block|does not match/)).includes('Found'), 'the gold');
    }],
    ['achievements and statistics', async () => {
        chat.length = 0;
        await run_('achievement give achievement.mineWood Alice', /Gave/);
        await until(() => chat.filter(line => /achievement/i.test(line)).length >= 2, 'two announcements');
        alice._client.write('client_command', { payload: 1 });
        const all = await until(() => seen.stats.find(packet => packet.entries.length > 3), 'the statistics');
        check(all.entries.some(entry => entry.name === 'achievement.mineWood' && entry.value === 1), 'mineWood is there');
        check(all.entries.some(entry => entry.name === 'stat.playOneMinute' && entry.value > 20), 'time is counted');
    }],
    ['a mob spawner spawns', async () => {
        await run_('gamemode survival Alice');
        await run_('time set 18000');
        await run_('setblock 2 4 6 mob_spawner 0 replace {EntityId:"Zombie",Delay:5s}', /Placed/);
        await until(async () => (await run_('testfor @e[type=Zombie]', /Found|Nobody/)).includes('Found'), 'a zombie', 15000);
        await run_('setblock 2 4 6 air');
        await run_('kill @e[type=Zombie]');
    }],
    ['stats write command results to scores', async () => {
        await run_('scoreboard objectives add done dummy');
        await run_('stats entity Alice set AffectedBlocks Total done', /Changed/);
        await run_('execute Alice ~ ~ ~ fill 10 4 20 12 4 20 stone');
        await run_('scoreboard players test Total done 3 3', /score|Score|match/i);
        await run_('stats entity Alice clear AffectedBlocks', /Changed/);
        await run_('execute Alice ~ ~ ~ fill 10 4 20 10 4 20 air');
        await run_('scoreboard players test Total done 3 3', /score|Score|match/i);
        await run_('setblock 20 4 24 command_block 0 replace {Command:"time query daytime"}', /Placed/);
        await run_('stats block 20 4 24 set QueryResult Clock done', /Changed/);
        await run_('time set 777');
        await run_('setblock 20 4 25 redstone_block');
        await sleep(300);
        await run_('scoreboard players test Clock done 777 800', /score|Score|match/i);
        await run_('stats entity Alice set Nonsense Total done', /no stat called/);
    }],
    ['the profiler writes a report', async () => {
        await run_('debug stop', /not running/);
        await run_('debug start', /Started/);
        await sleep(500);
        const answer = await run_('debug stop', /Watched/);
        const report = readFileSync(`${server.folder}/${answer.match(/debug\/\S+/)[0]}`, 'utf8');
        check(/entities +[\d.]+%/.test(report), 'the report lists entities');
    }],
    ['the world border can hurt more', async () => {
        await run_('worldborder damage amount 2', /Changed/);
        await run_('worldborder damage buffer 0', /Changed/);
        await run_('worldborder set 20');
        await run_('worldborder add 20');
        await run_('worldborder get', /40 blocks wide/);
        await run_('gamemode survival Bob');
        await run_('heal Bob');
        await run_('tp Bob 23 4 0');
        await until(() => bob.health <= 14, 'strong border damage', 3000);
        await run_('worldborder set 60000000');
        await run_('worldborder damage amount 0.2');
        await run_('worldborder damage buffer 5');
    }],
    ['people come back inside the border', async () => {
        await run_('worldborder set 6');
        for(let idx = 0; idx < 6; idx++) {
            const back = new Promise(done => bob.once('respawn', done));
            await run_('kill Bob');
            await Promise.race([back, sleep(3000)]);
            await until(() => bob.health > 0, 'back alive');
            await sleep(200);
            const { x, z } = bob.entity.position;
            check(Math.max(Math.abs(x), Math.abs(z)) < 3, `${x} ${z}`);
        }

        await run_('worldborder set 60000000');
    }],
    ['a beacon gives its effect', async () => {
        await run_('fill 29 4 29 31 4 31 iron_block');
        await run_('setblock 30 5 30 beacon 0 replace {Primary:1}', /Placed/);
        await run_('tp Alice 28 4 28');
        await until(() => Object.values(alice.entity.effects ?? {}).some(effect => effect.id === 1), 'speed', 9000);
    }],
];

const failed = await run('commands', scenarios);
alice.quit();
bob.quit();
await server.stop();
process.exit(failed ? 1 : 0);
