"""Spotify reader for Music, built into the `spotify` sidecar (scripts/fetch-binaries.sh).

One-shot: prints JSON to stdout and exits, so it costs nothing while music plays.
Read-only: never calls SpotAPI's write operations. SPOTIFY_COOKIE (env, never argv)
holds the user's spotify.com cookies.

  spotify playlists      -> [{"uri", "name", "thumb"}]        (needs SPOTIFY_COOKIE)
  spotify tracks <uri>   -> {"name", "thumb", "songs": [{"uri", "title", "artists", "ms", "thumb"}]}
  spotify liked          -> {"name", "thumb", "songs": [...]}  (needs SPOTIFY_COOKIE)
"""

import asyncio
import json
import os
import sys

from spotapi import Catalogue, Private
from spotapi.connection.http import HTTPClient
from wreq.dns import DnsOptions

# wreq's own resolver connects to IPv6 only, which fails on networks without an IPv6 route; use the OS resolver.
# shortcut: patches a SpotAPI class attribute, recheck when upgrading spotapi past 2.1.3.
HTTPClient._default_client_cfg["dns_options"] = DnsOptions(system_dns=True)


def song(track, duration):
    artists = track.artists.items if track.artists else []
    album = track.album_of_track
    covers = album.cover_art.sources if album and album.cover_art else []
    return {
        "uri": track.uri,
        "title": track.name,
        "artists": [a.profile.name for a in artists],
        "ms": duration.total_milliseconds if duration else 0,
        "thumb": covers[0].url if covers else None,
    }


def cover(meta):
    images = [s.url for i in (meta.images.items if meta.images else []) for s in i.sources]
    return images[0] if images else None


async def playlist(catalogue, uri):
    meta = await catalogue.get_playlist(uri)
    songs = [song(t, t.track_duration) async for page in catalogue.get_playlist_tracks(uri) for t in page]
    return {"name": meta.name, "thumb": cover(meta), "songs": songs}


async def covers(catalogue, uris):
    """Playlist covers, a few requests at a time; a playlist that fails just has none."""
    gate = asyncio.Semaphore(8)

    async def one(uri):
        async with gate:
            try:
                return cover(await catalogue.get_playlist(uri))
            except Exception:
                return None

    return await asyncio.gather(*(one(u) for u in uris))


async def run(cmd, arg):
    cookie = os.environ.get("SPOTIFY_COOKIE", "").strip()
    if cmd == "tracks" and not cookie:
        async with Catalogue() as catalogue:
            return await playlist(catalogue, arg)
    async with Private.from_cookies(cookie) as account:
        if cmd == "playlists":
            saved = [i async for i in account.library.items() if i.kind == "playlist"]
            # A Catalogue must be entered even when it borrows the account's session.
            async with Catalogue(account.session) as catalogue:
                thumbs = await covers(catalogue, [i.uri for i in saved])
            return [{"uri": i.uri, "name": i.name, "thumb": t} for i, t in zip(saved, thumbs)]
        if cmd == "tracks":
            async with Catalogue(account.session) as catalogue:
                return await playlist(catalogue, arg)
        if cmd == "liked":
            songs = [song(s.track, s.track.duration) async for page in account.liked_tracks.pages() for s in page if s.track]
            return {"name": "Liked Songs", "thumb": None, "songs": songs}
    raise SystemExit(f"unknown command: {cmd}")


if __name__ == "__main__":
    try:
        json.dump(asyncio.run(run(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None)), sys.stdout)
    except Exception as err:  # one line for the app's error toast
        print(f"{type(err).__name__}: {err}"[:300], file=sys.stderr)
        sys.exit(1)
