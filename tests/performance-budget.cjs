const assert=require('node:assert/strict');

// Hosted runners do not provide a stable wall-clock benchmark environment.
// Functional suites report timings; opt into a budget on a controlled machine.
module.exports=(label,elapsedMs)=>{
 const raw=process.env.FTAG_PERF_MAX_MS;
 if(raw===undefined)return;
 const limit=Number(raw);
 assert(Number.isFinite(limit)&&limit>0,'FTAG_PERF_MAX_MS must be a positive number');
 assert(elapsedMs<limit,`${label}: ${elapsedMs}ms exceeds ${limit}ms`);
};
