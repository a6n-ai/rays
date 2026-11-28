// Serves the Product Hunt badge from our own domain, so tracker blockers that block api.producthunt.com
// still show it, while the upvote count stays live. Falls back to the copy in public/badges.
const BADGE = /^producthunt-(dark|light)\.svg$/;
const POST_ID = '1334104';
const MAX_AGE = 3600;

export async function onRequestGet({ request, params, env, waitUntil }) {
	const m = BADGE.exec(params.name);
	if (!m) return env.ASSETS.fetch(request);
	const cache = caches.default;
	const hit = await cache.match(request);
	if (hit) return hit;
	try {
		const upstream = await fetch(`https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=${POST_ID}&theme=${m[1]}`);
		const body = await upstream.text();
		if (!upstream.ok || !body.includes('<svg')) throw new Error(`Product Hunt answered ${upstream.status}`);
		const res = new Response(body, {
			headers: { 'Content-Type': 'image/svg+xml', 'Cache-Control': `public, max-age=${MAX_AGE}` },
		});
		waitUntil(cache.put(request, res.clone()));
		return res;
	} catch {
		return env.ASSETS.fetch(request);
	}
}
