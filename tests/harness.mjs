import { spawn } from 'node:child_process';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import mineflayer from 'mineflayer';
import vec3 from 'vec3';

export const Vec3 = vec3.Vec3 ?? vec3;
export const sleep = ms => new Promise(done => setTimeout(done, ms));

const ROOT = resolve(import.meta.dirname, '..');

export async function until(check, what, limit = 6000) {
    const end = Date.now() + limit;
    while(Date.now() < end) {
        const ret = await check();
        if(ret) {
            return ret;
        }

        await sleep(25);
    }

    throw new Error(`timed out: ${what}`);
}

export function check(ok, what) {
    if(!ok) {
        throw new Error(what);
    }
}

export function near(actual, expected, slack, what) {
    check(Math.abs(actual - expected) <= slack, `${what}: got ${actual}, wanted ${expected}`);
}

export class Server {
    constructor(name, port, options = {}) {
        this.port = port;
        this.folder = join(ROOT, 'run', name);
        this.lines = [];
        rmSync(this.folder, { recursive: true, force: true });
        mkdirSync(this.folder, { recursive: true });
        const top = { port, 'online-mode': false, address: '127.0.0.1', 'view-distance': 4, ...options.top };
        const world = { generator: 'flat', seed: 'test', animals: false, monsters: false, ...options.world };
        const lines = object => Object.entries(object).map(([key, value]) => `${key} = ${JSON.stringify(value)}`);
        writeFileSync(join(this.folder, 'gravel.toml'), [...lines(top), '[world]', ...lines(world)].join('\n'));
    }

    async start() {
        const binary = process.env.GRAVEL ?? join(ROOT, 'target/release/gravel');
        const from = this.lines.length;
        this.process = spawn(binary, { cwd: this.folder });
        const read = data => this.lines.push(...String(data).split('\n').filter(Boolean));
        this.process.stdout.on('data', read);
        this.process.stderr.on('data', read);
        this.exit = new Promise(done => this.process.on('exit', code => done(code)));
        await until(() => this.lines.slice(from).some(line => line.includes('Ready in')), 'server start', 15000);
    }

    async command(line, answer) {
        const from = this.lines.length;
        this.process.stdin.write(`${line}\n`);
        if(!answer) {
            return sleep(120);
        }

        return until(() => this.lines.slice(from).find(line => answer.test(line)), `answer to ${line}`);
    }

    async stop() {
        this.process.stdin.write('stop\n');
        const code = await Promise.race([this.exit, sleep(15000).then(() => 'hung')]);
        if(code === 'hung') {
            this.process.kill('SIGKILL');
        }

        return code;
    }

    async bot(username, options = {}) {
        const bot = mineflayer.createBot({
            host: '127.0.0.1', port: this.port, username, version: '1.8.9', auth: 'offline', ...options
        });
        bot.problems = [];
        bot.on('error', error => bot.problems.push(`error: ${error.message}`));
        bot.on('kicked', reason => bot.problems.push(`kicked: ${reason}`));
        await Promise.race([
            new Promise(done => bot.once('spawn', done)),
            until(() => bot.problems[0], `${username} to spawn`, 12000).then(problem => {
                throw new Error(problem);
            })
        ]);
        await bot.waitForChunksToLoad();

        return bot;
    }
}

export async function run(name, scenarios) {
    let failed = 0;
    for(const [title, scenario] of scenarios) {
        try {
            await scenario();
            console.log(`ok    ${name}: ${title}`);
        }
        catch(error) {
            failed += 1;
            console.log(`FAIL  ${name}: ${title}: ${error.message}`);
        }
    }

    return failed;
}
