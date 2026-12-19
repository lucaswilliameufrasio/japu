(async () => {
    await document.fonts.ready;
    await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    const root = document.documentElement;
    const width = root.clientWidth;
    let covered = 0;
    let clipped = 0;
    let unnamed = 0;
    let contrast = 0;
    let skipped = 0;
    const issues = [];
    const visible = el => el.getClientRects().length &&
        el.checkVisibility({visibilityProperty:true,opacityProperty:true});
    // Structural selectors avoid printing page text, identifiers or form data.
    function report(rule, el, ratio) {
        if (issues.length >= 6) {
            return;
        }
        const path = [];
        for (let node = el; node && node !== root; node = node.parentElement) {
            const index = Array.prototype.indexOf.call(node.parentElement.children,node) + 1;
            path.unshift(index);
        }
        issues.push({rule, path, ratio});
    }
    function named(el) {
        const ids = (el.getAttribute('aria-labelledby') || '').split(/\s+/);
        if (ids.some(id => document.getElementById(id)?.textContent.trim()) ||
            el.getAttribute('aria-label')?.trim() || el.title?.trim() ||
            Array.from(el.labels || []).some(label => label.innerText.trim())) {
            return true;
        }
        if (el.matches('input[type=submit],input[type=reset]')) {
            return !el.hasAttribute('value') || !!el.value.trim();
        }
        if (el.matches('input[type=button]')) {
            return !!el.value.trim();
        }
        if (el.matches('input[type=image]')) {
            return !!el.alt.trim();
        }
        return el.matches('a,button,[role=button]') &&
            (el.innerText?.trim() || el.querySelector('img[alt]')?.alt.trim() ||
             el.querySelector('svg title')?.textContent.trim());
    }
    function luminance(color) {
        const rgb = /^rgb\((\d+), (\d+), (\d+)\)$/.exec(color);
        if (!rgb) {
            return undefined;
        }
        const [r,g,b] = rgb.slice(1).map(v => {
            const c = Number(v)/255;
            return c <= 0.04045 ? c/12.92 : ((c+0.055)/1.055)**2.4;
        });
        return 0.2126*r + 0.7152*g + 0.0722*b;
    }
    function ratioFor(el, style) {
        const fg = luminance(style.color);
        let bg;
        for (let node = el; node; node = node.parentElement) {
            const s = getComputedStyle(node);
            if (s.opacity !== '1' || s.filter !== 'none' || s.mixBlendMode !== 'normal') {
                return undefined;
            }
            if (bg !== undefined) {
                continue;
            }
            if (s.backgroundImage !== 'none') {
                return undefined;
            }
            if (s.backgroundColor !== 'rgba(0, 0, 0, 0)') {
                bg = luminance(s.backgroundColor);
                if (bg === undefined) {
                    return undefined;
                }
            }
        }
        if (fg === undefined || bg === undefined) {
            return undefined;
        }
        return (Math.max(fg,bg)+0.05)/(Math.min(fg,bg)+0.05);
    }
    const overflow = Math.max(0, root.scrollWidth - width);
    if (overflow) {
        for (const el of document.body.querySelectorAll('*')) {
            if (el.getBoundingClientRect().right > width && visible(el)) {
                report('overflow',el);
                break;
            }
        }
        if (document.body.getBoundingClientRect().right > width) {
            report('overflow',document.body);
        }
    }
    for (const control of document.querySelectorAll('a[href],button,input,textarea,select,[role="button"]')) {
        const rect = control.getBoundingClientRect();
        if (!rect.width || !rect.height || !visible(control)) {
            continue;
        }
        if (!named(control)) {
            unnamed++;
            report('sem-nome',control);
        }
        // inert (atrás de um modal) não recebe foco nem clique: não há o que cobrir
        if (getComputedStyle(control).pointerEvents === 'none' || control.closest('[inert]')) {
            continue;
        }
        if (rect.right > width && rect.left < width || rect.left < 0 && rect.right > 0) {
            clipped++;
            report('cortado',control);
        }
        const x = rect.left + rect.width / 2;
        const y = rect.top + rect.height / 2;
        if (x >= 0 && x < width && y >= 0 && y < innerHeight) {
            const hit = document.elementFromPoint(x,y);
            const label = hit?.closest('label');
            if (hit && !control.contains(hit) && !hit.contains(control) && label?.control !== control) {
                covered++;
                report('coberto',control);
            }
        }
    }
    const walker = document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);
    const seen = new Set();
    while (walker.nextNode()) {
        const node = walker.currentNode;
        const el = node.parentElement;
        if (!node.data.trim() || seen.has(el) || el.closest('script,style,noscript,svg,:disabled') || !visible(el)) {
            continue;
        }
        seen.add(el);
        const style = getComputedStyle(el);
        const ratio = ratioFor(el,style);
        if (ratio === undefined) {
            skipped++;
            continue;
        }
        const size = parseFloat(style.fontSize);
        const large = size >= 24 || (size >= 18.667 && Number(style.fontWeight) >= 700);
        if (ratio < (large ? 3 : 4.5)) {
            contrast++;
            report('contraste',el,ratio);
        }
    }
    return {
        width: innerWidth, height: innerHeight, covered, clipped, overflow,
        unnamed, contrast, skipped, issues,
        empty: !document.body.innerText.trim() &&
            !Array.from(document.querySelectorAll('img,svg,canvas,video,input,iframe,button,select,textarea'))
                .some(el => el.getClientRects().length && el.checkVisibility({visibilityProperty:true,opacityProperty:true}))
    };
})()
