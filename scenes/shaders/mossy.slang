import laurus;
import grain;

struct Properties
{
    [Colour(0.21, 0.19, 0.17)]
    [Hint("What colour the stone is")]
    float3 stone;

    [Colour(0.05, 0.11, 0.015)]
    [Hint("What colour the moss is")]
    float3 moss;

    [Number(0.5, 0.0, 1.0)]
    [Hint("How far down the moss has grown from the top")]
    float grown;

    [Number(0.25, 0.0, 1.0)]
    [Hint("How wet the stone is")]
    float wet;
};

float height(float3 at)
{
    return 0.012 * rough(at * 9.0, 5) + 0.02 * smoothstep(0.0, 0.18, cracks(warped(at * 2.6, 0.6)));
}

float3 slope(float3 at, float here)
{
    return float3(
        height(at + float3(STEP, 0.0, 0.0)) - here,
        height(at + float3(0.0, STEP, 0.0)) - here,
        height(at + float3(0.0, 0.0, STEP)) - here) / STEP;
}

Surface surfaceAt(Place place, Properties my)
{
    float3 at = varied(place);
    float here = height(at);
    float hollow = 1.0 - saturate(here / 0.026);
    float upward = place.normal.y * 0.5 + 0.5 + 0.35 * (rough(at * 5.0, 4) - 0.5) + 0.2 * hollow;
    float moss = smoothstep(1.02 - my.grown, 1.14 - my.grown, upward);
    float tufts = rough(at * 90.0, 3) * fades(place, 0.02);
    float wet = my.wet * (1.0 - moss) * smoothstep(0.2, 0.7, hollow + 0.4 * rough(at * 3.0, 3));
    float3 stone = my.stone * (0.55 + 0.9 * rough(at * 14.0, 4)) * lerp(1.0, 0.45, hollow);
    float3 leaves = my.moss * (0.3 + 1.4 * rough(at * 24.0, 4)) * (0.45 + 1.1 * tufts);
    Surface surface = Surface(place);

    surface.colour = lerp(stone * lerp(1.0, 0.55, wet), leaves, moss);
    surface.roughness = lerp(lerp(0.82, 0.12, wet), 0.95, moss);
    surface.occlusion = lerp(1.0, 0.55, hollow);
    surface.normal = place.leantAgainst(slope(at, here) * fades(place, 0.05) * lerp(0.9, 0.35, moss));

    return surface;
}
