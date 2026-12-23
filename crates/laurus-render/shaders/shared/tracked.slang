module tracked;

import shared.viewed;

public struct Track
{
    public float3 from;
    public float radius;
    public float3 to;
    public float pressed;
};

public struct Tracks
{
    public uint first;
    public uint count;
};

public struct Trodden
{
    public float metres;
    public float share;
    public float2 leans;
};

static const int CELLS_ACROSS = 128;
static const float WHOLE_WITHIN = 0.7;
static const float NONE_PAST = 1.2;
static const float HIGHEST_APART = 0.35;
static const float PRESSED_BY = 0.8;
static const float STEEPEST_SIDE = 1.2;

[[vk::binding(62, 0)]] StructuredBuffer<Tracks> cellsOfTracks;
[[vk::binding(63, 0)]] StructuredBuffer<Track> tracks;

public Trodden troddenAt(float3 place, float metresAcross)
{
    Trodden trodden = {};
    float3 at = place + frame.weather.eyeAmongTracks;
    int2 cell = int2(floor(at.xz)) + CELLS_ACROSS / 2;

    if (frame.weather.tracks == 0 || any(cell < 0) || any(cell >= CELLS_ACROSS))
    {
        return trodden;
    }

    Tracks here = cellsOfTracks[cell.y * CELLS_ACROSS + cell.x];

    for (uint number = here.first; number < here.first + here.count; number++)
    {
        Track track = tracks[number];
        float3 goes = track.to - track.from;
        float along = saturate(dot(at.xz - track.from.xz, goes.xz) / max(dot(goes.xz, goes.xz), 1e-8));
        float3 nearest = track.from + goes * along;
        float2 aside = at.xz - nearest.xz;
        float away = length(aside);
        float within = track.radius * WHOLE_WITHIN - metresAcross * 0.5;
        float past = track.radius * NONE_PAST + metresAcross * 0.5;
        float share = 1.0 - smoothstep(within, past, away);

        if (share <= trodden.share || abs(nearest.y - at.y) > HIGHEST_APART)
        {
            continue;
        }

        float part = saturate((away - within) / (past - within));
        float steep = 6.0 * part * (1.0 - part) / (past - within);

        trodden.share = share;
        trodden.metres = track.pressed * PRESSED_BY * share;
        trodden.leans = aside / max(away, 1e-4) * min(steep * track.pressed * PRESSED_BY, STEEPEST_SIDE);
    }

    return trodden;
}
