import laurus;
import grain;

struct Properties
{
    [Colour(0.2, 0.19, 0.18)]
    [Hint("What colour the stones are")]
    float3 stone;

    [Number(0.8, 0.2, 3.0)]
    [Hint("How long a stone is, in metres")]
    float metres;

    [Number(0.5, 0.0, 1.0)]
    [Hint("How much of it lies under puddles")]
    float puddles;
};

struct Stone
{
    float2 number;
    float edge;
};

Stone stoneAt(float2 at, float metres)
{
    float2 laid = at / float2(metres, metres * 0.6);
    Stone stone;

    laid.x += 0.5 * fmod(abs(floor(laid.y)), 2.0);
    stone.number = floor(laid);

    float2 within = abs(frac(laid) - 0.5) * 2.0;
    float2 gap = (1.0 - within) * float2(metres, metres * 0.6) * 0.5;

    stone.edge = min(gap.x, gap.y);

    return stone;
}

float height(float2 at, float metres)
{
    Stone stone = stoneAt(at, metres);
    float rounded = smoothstep(0.004, 0.03, stone.edge);
    float lies = scattered(float3(stone.number, 3.0)) * 0.01;
    float worn = rough(float3(at * 7.0, stone.number.x), 5) * 0.012;

    return rounded * (0.02 + lies + worn);
}

Surface surfaceAt(Place place, Properties my)
{
    float2 at = place.world.xz;
    float here = height(at, my.metres);
    float2 slope = float2(
        height(at + float2(STEP, 0.0), my.metres) - here,
        height(at + float2(0.0, STEP), my.metres) - here) / STEP;
    Stone stone = stoneAt(at, my.metres);
    float gone = rough(float3(at * 0.55, 2.0), 4);
    float level = lerp(-0.01, 0.046, smoothstep(0.62 - my.puddles * 0.4, 0.8 - my.puddles * 0.4, gone));
    float under = smoothstep(-0.001, 0.004, level - here);
    float damp = smoothstep(-0.02, 0.0, level - here);
    float grain = rough(float3(at * 24.0, stone.number.y), 4);
    float gap = 1.0 - smoothstep(0.004, 0.03, stone.edge);
    float3 dry = my.stone * (0.7 + 0.6 * scattered(float3(stone.number, 9.0))) * (0.55 + 0.9 * grain);
    Surface surface = Surface(place);

    surface.colour = lerp(dry, my.stone * 0.18, gap) * lerp(1.0, 0.4, damp);
    surface.roughness = lerp(lerp(0.78, 0.3, damp), 0.02, under);
    surface.reflectance = lerp(0.04, 0.02, under);
    surface.occlusion = lerp(1.0, 0.5, gap * (1.0 - under));
    surface.normal = normalize(
        place.normal - float3(slope.x, 0.0, slope.y) * (1.0 - under) * fades(place, 0.04));

    return surface;
}
