(() => {
    const entries = type => {
        if (!PerformanceObserver.supportedEntryTypes.includes(type)) return;
        const observer = new PerformanceObserver(() => {});
        observer.observe({type,buffered:true});
        const list = observer.takeRecords();
        observer.disconnect();
        return list;
    };
    const nav = performance.getEntriesByType('navigation')[0];
    const shifts = entries('layout-shift');
    let cls = 0, sum = 0, start = 0, last = 0;
    for (const shift of shifts || []) {
        if (shift.hadRecentInput) continue;
        const t = shift.startTime;
        if (!sum || t-last >= 1000 || t-start >= 5000) {
            start=t;
            sum=0;
        }
        last=t;
        sum+=shift.value;
        cls=Math.max(cls,sum);
    }
    const events = new Map();
    for (const event of entries('event') || []) {
        if (event.interactionId) {
            events.set(event.interactionId, Math.max(events.get(event.interactionId)||0,event.duration));
        }
    }
    const durations = [...events.values()].sort((a,b)=>b-a);
    return {ttfb_ms:nav?.responseStart,load_ms:nav?.loadEventEnd || null,
        fcp_ms:performance.getEntriesByName('first-contentful-paint')[0]?.startTime,
        lcp_ms:entries('largest-contentful-paint')?.at(-1)?.startTime,
        cls:shifts ? cls : null,inp_ms:durations[Math.floor(durations.length/50)]};
})()
