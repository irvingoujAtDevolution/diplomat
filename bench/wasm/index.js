// Benchmarking framework that we're using
import 'https://unpkg.com/lodash@4.17.11/lodash.js';
import 'https://unpkg.com/benchmark@2.1.4/benchmark.js';

import wbindgen_init, {
    zlib_decode_routine_n_times,
    get_zlib_info,
} from './pkg/wasm.js';
import { Lock } from './utils.js';

function makeBenchmarks() {
    const benchmarks = new Map();

    benchmarks.zlib_decode_routine_n_times = () => zlib_decode_routine_n_times(get_zlib_info(), 100);

    return benchmarks;
}

function run() {
    const benchmarks = makeBenchmarks();

    const benchmarkLock = new Lock();
    for (const td of document.querySelectorAll('td.bm')) {
        const bm = benchmarks[td.id];
        if (typeof bm !== 'function')
            throw new Error(`no benchmark registered for ${td.id}`);

        const run = document.createElement('a');
        run.href = '#';
        run.innerText = '(run)';
        run.onclick = function() {
            benchmarkLock.withLock(async () => {
                await executeAndUpdate(td.id, bm, td);
            });
            run.remove();
            td.innerText = 'executing ...';
            return false;
        };
        td.appendChild(run);
    }
}

async function executeAndUpdate(name, bm, td) {
    const result = await executeBenchmark(name, bm);
    console.log(result.target);
    const rme = Math.round(result.target.stats.rme * 100) / 100;
    const mean = Math.round(result.target.stats.mean);
    td.innerText = `${mean}(s) ±${rme}%`;
}

function executeBenchmark(name, bm) {
    return new Promise((resolve, reject) => {
        const suite = new Benchmark.Suite();
        suite.add(name, bm);
        suite.on('cycle', resolve);
        suite.run({ async: true });
    });
}

wbindgen_init('./pkg/wasm_bg.wasm')
    .then(() => {
        if (document.readyState === 'loading')
            document.addEventListener('DOMContentLoaded', run);
        else
            run();
    })
    .catch(console.error);