(async () => {
    await document.fonts.ready;
    await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    const root = document.documentElement;
    const width = root.clientWidth;
    let covered = 0;
    let clipped = 0;
    for (const control of document.querySelectorAll('a[href],button,input,textarea,select,[role="button"]')) {
        const rect = control.getBoundingClientRect();
        if (!rect.width || !rect.height || !control.checkVisibility({visibilityProperty:true,opacityProperty:true})
            || getComputedStyle(control).pointerEvents === 'none') {
            continue;
        }
        if (rect.right > width && rect.left < width || rect.left < 0 && rect.right > 0) {
            clipped++;
        }
        const x = rect.left + rect.width / 2;
        const y = rect.top + rect.height / 2;
        if (x >= 0 && x < width && y >= 0 && y < innerHeight) {
            const hit = document.elementFromPoint(x,y);
            const label = hit?.closest('label');
            if (hit && !control.contains(hit) && !hit.contains(control) && label?.control !== control) {
                covered++;
            }
        }
    }
    return {
        width: innerWidth, height: innerHeight, covered, clipped,
        overflow: Math.max(0, root.scrollWidth - width),
        empty: !document.body.innerText.trim() &&
            !Array.from(document.querySelectorAll('img,svg,canvas,video,input,iframe,button,select,textarea'))
                .some(el => el.getClientRects().length && el.checkVisibility({visibilityProperty:true,opacityProperty:true}))
    };
})()
