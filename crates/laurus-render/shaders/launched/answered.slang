import generated.colour;
import shared.viewed;
import shared.wanting;
import shared.world;

static const uint WORDS_OF_A_ROW = 36;
static const uint IN_WORKING_SPACE = 1;
static const uint IS_RELIEF = 4;
static const uint IS_FINISH_IN_GREEN = 8;

struct WordsOfARow
{
    uint each[WORDS_OF_A_ROW];
};

static Coded asked;

bool isOfThisTable(uint texture)
{
    return (texture & BITS_OF_THE_SLOT) < frame.forCodes.textures
        && (texture >> SAMPLING_FROM) < WAYS_A_TEXTURE_IS_READ;
}

bool isWhatWasMet(uint beside, uint3 corners)
{
    return beside == asked.beside && all(corners == asked.corners) && beside != NOTHING_BESIDE;
}

bool isItsTurnToTell()
{
    uint among = frame.tellsOneIn;

    if (among == 0)
    {
        return false;
    }

    uint now = frame.index % (among * among);

    return all(DispatchRaysIndex().xy % among == uint2(now % among, now / among));
}

void hears(uint texture, Reach reach)
{
    if (!isItsTurnToTell())
    {
        return;
    }

    uint slot = texture & BITS_OF_THE_SLOT;
    uint told;
    uint stride;
    float2 size;

    wanted.GetDimensions(told, stride);
    textures[NonUniformResourceIndex(slot)].GetDimensions(size.x, size.y);

    if ((slot + 1) * WORDS_OF_A_SLOT > told)
    {
        return;
    }

    float texels = max(texelsBetweenReads(size, reach), 1e-6);

    asks(texture, toldOf(sqrt(size.x * size.y) / texels), reach.level < 0.0 ? BY_PIXELS : BY_RAYS);
}

[noinline]
uint laurusWord(uint4 rows, uint word)
{
    if (any(rows != asked.rows))
    {
        return 0;
    }

    Material row = materials[rows[(word / WORDS_OF_A_ROW) & 3]];

    return reinterpret<WordsOfARow>(row).each[word % WORDS_OF_A_ROW];
}

[noinline]
float4 laurusReads(uint texture, uint kind, float2 at, float4 reached, float level)
{
    if (texture == NO_TEXTURE || !isOfThisTable(texture))
    {
        return (kind & IS_RELIEF) != 0 ? float4(0.5, 0.5, 1.0, 1.0) : float4(1.0);
    }

    Reach reach;

    reach.over = reached.xy;
    reach.under = reached.zw;
    reach.level = level;

    hears(texture, reach);

    float4 held = sampled(texture, at, reach);

    if ((kind & IS_FINISH_IN_GREEN) != 0)
    {
        return held.gbra;
    }

    if ((kind & (IN_DISPLAY_P3 | IN_WORKING_SPACE)) != 0)
    {
        held.rgb = mul(BT709_FROM_WORKING, working(held.rgb, kind));
    }

    return held;
}

[noinline]
float4 laurusTint(uint beside, uint3 corners, float2 between)
{
    if (!isWhatWasMet(beside, corners))
    {
        return 1.0;
    }

    Stream stream = Stream.at(beside);

    if (stream.tints == 0)
    {
        return 1.0;
    }

    return stream.tint(corners.x) * (1.0 - between.x - between.y)
        + stream.tint(corners.y) * between.x
        + stream.tint(corners.z) * between.y;
}

[noinline]
uint laurusSet(
    uint set,
    uint beside,
    uint3 corners,
    float2 between,
    float4 spans,
    float metres,
    inout float2 at,
    inout float4 reached,
    inout float level)
{
    if (set == 0)
    {
        return 1;
    }

    if (!isWhatWasMet(beside, corners))
    {
        return 0;
    }

    Stream stream = Stream.at(beside);

    if (set > stream.sets)
    {
        return 0;
    }

    float2 first = stream.spot(corners.x, set);
    float2 right = stream.spot(corners.y, set) - first;
    float2 down = stream.spot(corners.z, set) - first;

    at = first + right * between.x + down * between.y;

    if (level < 0.0)
    {
        reached.xy = heldToATexture(right * spans.x + down * spans.y);
        reached.zw = heldToATexture(right * spans.z + down * spans.w);
    }
    else
    {
        level = sqrt(abs(right.x * down.y - right.y * down.x)) * metres;
    }

    return 1;
}

[noinline]
float2 laurusHeld(float2 stretched)
{
    return heldToATexture(stretched);
}

[noinline]
float3 laurusCorner(uint cornersAt, uint corner)
{
    if (cornersAt != asked.cornersAt || !any(corner == asked.corners))
    {
        return 0.0;
    }

    return gridPlace(cornersAt, corner);
}

[noinline]
void laurusChosen(
    uint4 rows,
    uint beside,
    uint cornersAt,
    uint3 corners,
    float2 between,
    float4 spans,
    float metres,
    float2 at,
    float4 reached,
    float level,
    float4 alongX,
    float4 alongY,
    float4 alongZ,
    float3 fromTheEye,
    float3 place,
    float3 normal,
    float4 tangent,
    float seconds,
    uint thing,
    inout float3 colour,
    inout float3 finish,
    inout float3 leaned,
    inout float4 glow)
{
    float2 spot = at;
    float4 wide = reached;
    float far = level;
    uint word = laurusWord(rows, thing);
    uint found = laurusSet(word, beside, corners, between, spans, metres, spot, wide, far);

    colour = laurusReads(word, found, laurusHeld(spot), wide, far).rgb;
    finish = laurusCorner(cornersAt, word);
    glow = laurusTint(beside, corners, between);
}

[shader("callable")]
void computeMain(inout Coded coded)
{
    float3 colour = coded.colour;
    float3 finish = coded.finish;
    float3 leaned = coded.leaned;
    float4 glow = coded.glow;

    asked = coded;
    laurusChosen(
        coded.rows,
        coded.beside,
        coded.cornersAt,
        coded.corners,
        coded.between,
        coded.spans,
        coded.metres,
        coded.at,
        coded.reached,
        coded.level,
        coded.alongX,
        coded.alongY,
        coded.alongZ,
        coded.fromTheEye,
        coded.place,
        coded.normal,
        coded.tangent,
        coded.seconds,
        coded.thing,
        colour,
        finish,
        leaned,
        glow);

    coded.colour = colour;
    coded.finish = finish;
    coded.leaned = leaned;
    coded.glow = glow;
}
