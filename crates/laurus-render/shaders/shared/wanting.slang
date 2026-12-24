module wanting;

import shared.pictured;
import shared.viewed;
import shared.world;

public static const uint WORDS_OF_A_SLOT = 2;
public static const uint BY_PIXELS = 0;
public static const uint BY_RAYS = 1;
static const float FINEST_TOLD_IN_HALVES = 60.0;
static const uint THE_FINEST = 61;
static const float MOST_ALONG_ONE_WAY = 16.0;
static const float AS_GOOD_AS_ROUND = 0.1;
static const float LEAST_SHARE_TOLD = 0.02;

[[vk::binding(47, 0)]] public RWStructuredBuffer<uint> wanted;

static const uint HITS_TOLD_IN_TURN = 4;
static const uint NOTHING_MET = 0xffffffff;

static bool isItsTurn = false;
static uint hitToTellOf = 0;
static uint materialMet = NOTHING_MET;
static float levelMet = 0.0;

public void takesItsTurnToTell(uint2 thread)
{
    uint among = frame.tellsOneIn;

    if (among == 0)
    {
        return;
    }

    uint now = frame.index % (among * among);

    uint2 block = thread / among;

    isItsTurn = all(thread % among == uint2(now % among, now / among));
    hitToTellOf = (frame.index / (among * among) + block.x + block.y) % HITS_TOLD_IN_TURN;
}

public float texelsBetweenReads(float2 size, Reach reach)
{
    if (reach.level >= 0.0)
    {
        return reach.level * sqrt(size.x * size.y);
    }

    float2 over = reach.over * size;
    float2 under = reach.under * size;
    float longest = max(max(length(over), length(under)), 1e-6);
    float across = max(abs(over.x * under.y - over.y * under.x) / longest, 1e-6);
    float readsAlong = exp2(ceil(log2(longest / across) - AS_GOOD_AS_ROUND));

    return longest / min(readsAlong, MOST_ALONG_ONE_WAY);
}

public uint toldOf(float readsAcrossASide)
{
    float halves = ceil(2.0 * log2(readsAcrossASide) - 1e-3);

    return 1 + uint(clamp(halves, 0.0, FINEST_TOLD_IN_HALVES));
}

public void asks(uint texture, uint told, uint by)
{
    if (texture == NO_TEXTURE)
    {
        return;
    }

    uint at = (texture & BITS_OF_THE_SLOT) * WORDS_OF_A_SLOT + by;

    if (wanted[at] < told)
    {
        InterlockedMax(wanted[at], told);
    }
}

void wants(uint texture, Reach reach, uint by)
{
    if (texture == NO_TEXTURE)
    {
        return;
    }

    float2 size;

    textures[NonUniformResourceIndex(texture & BITS_OF_THE_SLOT)].GetDimensions(size.x, size.y);

    float texels = max(texelsBetweenReads(size, reach), 1e-6);

    asks(texture, toldOf(sqrt(size.x * size.y) / texels), by);
}

void groundWants(Material material, Laying laying)
{
    wants(material.colourTexture, laying.reach, BY_PIXELS);
    wants(material.surfaceTexture, laying.reach, BY_PIXELS);
    wants(material.reliefTexture, laying.reach, BY_PIXELS);

    float4 over = sharesOfTheCovers(material, laying);
    uint covers = coversOf(material);

    for (uint index = 0; index < covers; index++)
    {
        float share = index == 0 ? saturate(1.0 - dot(over, float4(1.0))) : over[index - 1];

        if (share < LEAST_SHARE_TOLD)
        {
            continue;
        }

        Covering covering = coveringOf(material, index);
        Material laid = materials[covering.material];
        Reach reach;

        reach.over = laying.reach.over * covering.turns;
        reach.under = laying.reach.under * covering.turns;
        reach.level = laying.reach.level < 0.0 ? -1.0 : laying.reach.level * covering.turns;
        wants(laid.colourTexture, reach, BY_PIXELS);
        wants(laid.surfaceTexture, reach, BY_PIXELS);
        wants(laid.reliefTexture, reach, BY_PIXELS);
    }
}

void pixelWants(Material material, Laying laying)
{
    if ((material.flags & GROUND) != 0)
    {
        groundWants(material, laying);

        return;
    }

    wants(material.colourTexture, laying.reach, BY_PIXELS);
    wants(material.surfaceTexture, laying.ofTheSurface(material), BY_PIXELS);
    wants(material.occlusionTexture, laying.reach, BY_PIXELS);

    if ((material.flags & WAVES) == 0)
    {
        wants(material.reliefTexture, laying.ofTheRelief(material), BY_PIXELS);
    }

    if (any(material.glow > 0.0))
    {
        wants(material.glowTexture, laying.ofTheGlow(material), BY_PIXELS);
    }

    if ((material.flags & REFLECTS_IN_COLOUR) != 0)
    {
        wants(material.strengthTexture, laying.ofTheStrength(material), BY_PIXELS);
        wants(material.reflectedTexture, laying.ofWhatIsReflected(material), BY_PIXELS);
    }

    if (isUncommon(material))
    {
        Uncommon uncommon = uncommonOf(material);

        wants(uncommon.sheenTexture, laying.byTheSet(uncommon.setOfTheSheen()).reach, BY_PIXELS);
        wants(uncommon.sheenRoughnessTexture, laying.byTheSet(uncommon.setOfItsRoughness()).reach, BY_PIXELS);
        wants(uncommon.metresSeepedTexture, laying.byTheSet(uncommon.setOfTheMetresSeeped()).reach, BY_PIXELS);
        wants(uncommon.shareThatSeepsTexture, laying.byTheSet(uncommon.setOfTheShareThatSeeps()).reach, BY_PIXELS);
        wants(uncommon.seepsForwardTexture, laying.byTheSet(uncommon.setOfHowForwardItSeeps()).reach, BY_PIXELS);
        wants(uncommon.coatTexture, laying.byTheSet(uncommon.setOfTheCoat()).reach, BY_PIXELS);
        wants(uncommon.coatRoughnessTexture, laying.byTheSet(uncommon.setOfTheRoughnessOfTheCoat()).reach, BY_PIXELS);
        wants(uncommon.coatReliefTexture, laying.byTheSet(uncommon.setOfTheReliefOfTheCoat()).reach, BY_PIXELS);
        wants(uncommon.grainTexture, laying.byTheSet(uncommon.setOfTheGrain()).reach, BY_PIXELS);
    }

    if ((material.flags & (CUT_BELOW | CUT_BY_CHANCE)) != 0)
    {
        asks(material.colourTexture, THE_FINEST, BY_RAYS);
    }
}

void allAsk(Material material, uint told, uint by)
{
    asks(material.colourTexture, told, by);
    asks(material.surfaceTexture, told, by);
    asks(material.reliefTexture, told, by);
}

void rayWants(Material material, float level)
{
    if ((material.flags & GROUND) != 0)
    {
        uint covers = coversOf(material);

        for (uint index = 0; index < covers; index++)
        {
            Covering covering = coveringOf(material, index);
            float turned = max(level * covering.turns, 1e-6);

            allAsk(materials[covering.material], toldOf(1.0 / turned), BY_RAYS);
        }

        return;
    }

    uint told = toldOf(1.0 / max(level, 1e-6));

    allAsk(material, told, BY_RAYS);
    asks(material.glowTexture, told, BY_RAYS);
    asks(material.strengthTexture, told, BY_RAYS);
    asks(material.reflectedTexture, told, BY_RAYS);
    asks(material.occlusionTexture, told, BY_RAYS);

    if (isUncommon(material))
    {
        Uncommon uncommon = uncommonOf(material);

        asks(uncommon.sheenTexture, told, BY_RAYS);
        asks(uncommon.sheenRoughnessTexture, told, BY_RAYS);
        asks(uncommon.metresSeepedTexture, told, BY_RAYS);
        asks(uncommon.shareThatSeepsTexture, told, BY_RAYS);
        asks(uncommon.seepsForwardTexture, told, BY_RAYS);
        asks(uncommon.coatTexture, told, BY_RAYS);
        asks(uncommon.coatRoughnessTexture, told, BY_RAYS);
        asks(uncommon.coatReliefTexture, told, BY_RAYS);
        asks(uncommon.grainTexture, told, BY_RAYS);
    }

    if ((material.flags & (CUT_BELOW | CUT_BY_CHANCE)) != 0)
    {
        asks(material.colourTexture, THE_FINEST, BY_RAYS);
    }
}

public void tellsWhatAPixelWants(Material material, Laying laying)
{
    if (isItsTurn)
    {
        pixelWants(material, laying);
    }
}

public void tellsHowFineTheSkyIsWanted(float radians, uint by)
{
    if (isItsTurn && showsAPicture())
    {
        wants(frame.skyPicture, reachOverThePicture(radians), by);
    }
}

public void remembersWhatARayMet(uint material, Laying laying, uint step)
{
    if (step <= hitToTellOf)
    {
        materialMet = material;
        levelMet = laying.reach.level;
    }
}

public void tellsWhatTheRaysMet()
{
    if (isItsTurn && materialMet != NOTHING_MET)
    {
        rayWants(materials[materialMet], levelMet);
    }
}
