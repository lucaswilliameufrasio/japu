(async () => {
    const anchors = Array.from(document.querySelectorAll('a[href]'));
    const unique = new Set();
    const jobs = [];
    for (const [i, a] of anchors.entries()) {
        if (jobs.length === 32) break;
        const url = URL.parse(a.href);
        if (!url || url.origin !== location.origin || url.protocol !== 'http:' ||
            url.username || url.password || url.search || a.hasAttribute('download') ||
            unique.has(url.href)) continue;
        unique.add(url.href);
        jobs.push(async () => {
            let status = 0;
            try {
                if (url.pathname === location.pathname && url.hash) {
                    const id = decodeURIComponent(url.hash.slice(1));
                    status = document.getElementById(id) || document.getElementsByName(id).length ? 200 : 404;
                } else {
                    const response = await fetch(url, {method:'HEAD',redirect:'manual',
                        credentials:'omit',signal:AbortSignal.timeout(2000)});
                    status = response.type === 'opaqueredirect' ? 302 : response.status;
                }
            } catch {}
            return {index:i+1,status};
        });
    }
    const results = [];
    for (let i=0; i<jobs.length; i+=4) {
        results.push(...await Promise.all(jobs.slice(i,i+4).map(job => job())));
    }
    return {results,skipped:anchors.length-jobs.length};
})()
