static const uint WORDS_OF_A_ROW = 36;
static const uint IN_WORKING_SPACE = 1;
static const uint IS_RELIEF = 4;
static const uint IS_FINISH_IN_GREEN = 8;

struct WordsOfARow
{
    uint each[WORDS_OF_A_ROW];
};

static Coded asked;
static float isThereByCode = WHOLLY_THERE;
static float letsThroughByCode = 0.0;
static float4 sheenByCode = 0.0;
static float4 seepingByCode = 0.0;
static float seepsForwardByCode = 0.0;
static float2 coatByCode = 0.0;
static float3 coatFacesByCode = 0.0;
static float grainByCode = 0.0;
static float3 grainRunsByCode = 0.0;

bool isOfThisTable(uint texture)
{
    return (texture & BITS_OF_THE_SLOT) < frame.forCodes.textures
        && (texture >> SAMPLING_FROM) < WAYS_A_TEXTURE_IS_READ;
}

bool isWhatWasMet(uint beside, uint3 corners)
{
    return beside == asked.beside && all(corners == asked.corners) && beside != NOTHING_BESIDE;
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
float laurusCut(float alpha, float metal)
{
    isThereByCode = alpha;

    return metal;
}

[noinline]
float laurusCutInTime(float alpha, float metal)
{
    return laurusCut(alpha, metal);
}

[noinline]
float laurusLets(float share, float metal)
{
    letsThroughByCode = share;

    return metal;
}

[noinline]
float laurusSheens(float3 colour, float roughness, float metal)
{
    sheenByCode = float4(colour, roughness);

    return metal;
}

[noinline]
float laurusSeeps(float3 metres, float share, float forward, float metal)
{
    seepingByCode = float4(metres, share);
    seepsForwardByCode = forward;

    return metal;
}

[noinline]
float laurusCoats(float strength, float roughness, float3 normal, float metal)
{
    coatByCode = float2(strength, roughness);
    coatFacesByCode = normal;

    return metal;
}

[noinline]
float laurusGrains(float strength, float3 along, float metal)
{
    grainByCode = strength;
    grainRunsByCode = along;

    return metal;
}

uint2 polishOfTheCode(Coded coded)
{
    if (!all(isfinite(coatByCode)) || !isfinite(grainByCode))
    {
        return 0;
    }

    Polish polish = Polish.none(leanedTo(coatFacesByCode, coded.normal));

    polish.coat = coatByCode.x * saturate(coded.finish.z);
    polish.coatRoughness = coatByCode.y;

    polish.grain = grainByCode;
    polish.along = leanedTo(grainRunsByCode, coded.tangent.xyz);

    return polish.packedAbout(leanedTo(coded.leaned, coded.normal));
}

uint2 seepingOfTheCode()
{
    Seeping seeping;

    seeping.metres = seepingByCode.rgb;
    seeping.share = seepingByCode.a;
    seeping.forward = seepsForwardByCode;
    seeping.givesBack = 1.0;
    seeping.isFromBehind = false;

    return all(isfinite(seepingByCode)) && isfinite(seepsForwardByCode) && any(seepingByCode.rgb > 0.0)
        ? seeping.packed()
        : uint2(0);
}

uint sheenOfTheCode(float open)
{
    return all(isfinite(sheenByCode))
        ? packedSheen(working(sheenByCode.rgb, IN_BT709) * saturate(open), sheenByCode.a)
        : 0;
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
