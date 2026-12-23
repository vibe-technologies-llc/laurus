module drawing;

import shared.chance;
import shared.shape;
import shared.shedding;
import shared.viewed;
import shared.world;

static const float NEAREST_BOUGH = 1e-4;
static const float LEAST_FACED = 0.05;
static const uint WORDS_OF_A_BOUGH = 8;
static const uint BOUGHS_OF_A_PAIR = 2;

public struct Bough
{
    public float3 centre;
    public float radius;
    public float power;
    public uint toward;
    public float within;
    public uint what;
};

[[vk::binding(31, 0)]] public StructuredBuffer<Bough> boughs;

public struct Drawn
{
    public uint instance;
    public uint triangle;
    public uint lamp;
    public float share;
};

float givenBy(Bough bough, Stands stands)
{
    if (bough.power <= 0.0)
    {
        return 0.0;
    }

    float3 to = bough.centre - stands.place;
    float squared = dot(to, to);
    float spanned = bough.radius * bough.radius;
    float given = bough.power / max(max(squared, spanned), NEAREST_BOUGH);

    if (squared <= spanned)
    {
        return given;
    }

    float sine = sqrt(spanned / squared);
    float cosine = sqrt(max(1.0 - spanned / squared, 0.0));
    float3 toward = to / sqrt(squared);

    if (any(stands.facing != 0.0))
    {
        float faced = dot(stands.facing, toward);

        given *= faced >= cosine
            ? 1.0
            : max(faced * cosine + sqrt(max(1.0 - faced * faced, 0.0)) * sine, LEAST_FACED);
    }

    if (bough.within > -1.0)
    {
        float sineWithin = sqrt(max(1.0 - bough.within * bough.within, 0.0));
        bool reachesAllWays = sineWithin * cosine + bough.within * sine <= 0.0;

        if (!reachesAllWays
            && dot(unfoldedFrom(bough.toward), -toward) < bough.within * cosine - sineWithin * sine)
        {
            return 0.0;
        }
    }

    return given;
}

Bough boughIn(uint heaped, uint index)
{
    uint at = heaped + index * WORDS_OF_A_BOUGH;
    Bough bough;

    bough.centre = asfloat(uint3(heap[at], heap[at + 1], heap[at + 2]));
    bough.radius = asfloat(heap[at + 3]);
    bough.power = asfloat(heap[at + 4]);
    bough.toward = heap[at + 5];
    bough.within = asfloat(heap[at + 6]);
    bough.what = heap[at + 7];

    return bough;
}

uint numberOfTheLamp(uint what)
{
    return what & ~(A_LAMP | HAS_A_PATTERN);
}

interface ITree
{
    uint levels();
    Bough bough(uint index);
    float given(Bough bough, Stands stands);
};

struct OfAllLights : ITree
{
    uint levels()
    {
        return frame.levelsOfTheBoughs;
    }

    Bough bough(uint index)
    {
        return boughs[index];
    }

    float given(Bough bough, Stands stands)
    {
        float given = givenBy(bough, stands);

        return given > 0.0 && (bough.what & A_LAMP) != 0 && isOfAPattern(bough.what)
            ? given * lamps[numberOfTheLamp(bough.what)].roughlySentTo(stands.place - frame.eyeFromTheBoughs)
            : given;
    }
};

struct OfAllLightsWhicheverWayTheyFace : ITree
{
    uint levels()
    {
        return frame.levelsOfTheBoughs;
    }

    Bough bough(uint index)
    {
        return boughs[index];
    }

    float given(Bough bough, Stands stands)
    {
        bough.within = -1.0;

        return givenBy(bough, stands);
    }
};

struct OfOneMesh : ITree
{
    uint heaped;
    uint deep;

    uint levels()
    {
        return deep;
    }

    Bough bough(uint index)
    {
        return boughIn(heaped, index);
    }

    float given(Bough bough, Stands stands)
    {
        return givenBy(bough, stands);
    }
};

struct Climbed
{
    uint what;
    float share;
};

Climbed climbed<Tree : ITree>(Tree tree, Stands stands, float chance)
{
    Climbed climbed;
    uint index = 1;
    uint levels = tree.levels();

    climbed.what = NO_LIGHT;
    climbed.share = 1.0;

    if (levels == 0)
    {
        climbed.what = tree.bough(index).what;

        return climbed;
    }

    for (uint level = 0; level < levels; level++)
    {
        Bough one = tree.bough(index * BOUGHS_OF_A_PAIR);
        Bough other = tree.bough(index * BOUGHS_OF_A_PAIR + 1);
        float given = tree.given(one, stands);
        float both = given + tree.given(other, stands);

        if (!(both > 0.0))
        {
            climbed.share = 0.0;

            return climbed;
        }

        float share = given / both;
        bool isOne = chance < share;

        chance = min(
            isOne ? chance / share : (chance - share) / (1.0 - share),
            JUST_BELOW_ONE);
        climbed.share *= isOne ? share : 1.0 - share;
        climbed.what = isOne ? one.what : other.what;
        index = index * BOUGHS_OF_A_PAIR + (isOne ? 0 : 1);
    }

    return climbed;
}

float shareOfTheSlot<Tree : ITree>(Tree tree, Stands stands, uint slot)
{
    uint index = 1;
    float share = 1.0;

    for (uint level = tree.levels(); level > 0; level--)
    {
        uint turn = (slot >> (level - 1)) & 1;
        float one = tree.given(tree.bough(index * BOUGHS_OF_A_PAIR), stands);
        float other = tree.given(tree.bough(index * BOUGHS_OF_A_PAIR + 1), stands);
        float both = one + other;

        if (!(both > 0.0))
        {
            return 0.0;
        }

        share *= (turn == 0 ? one : other) / both;
        index = index * BOUGHS_OF_A_PAIR + turn;
    }

    return share;
}

Stands seenFromWithin(Instance instance, Stands stands)
{
    float3x4 grown = instance.worldFromGrid;
    float3 x = float3(grown[0][0], grown[1][0], grown[2][0]);
    float3 y = float3(grown[0][1], grown[1][1], grown[2][1]);
    float3 z = float3(grown[0][2], grown[1][2], grown[2][2]);
    float3 from = stands.place - float3(grown[0][3], grown[1][3], grown[2][3]);
    float3 acrossX = cross(y, z);
    float3 acrossY = cross(z, x);
    float3 acrossZ = cross(x, y);
    float whole = dot(x, acrossX);
    Stands within;

    within.place = whole != 0.0
        ? float3(dot(acrossX, from), dot(acrossY, from), dot(acrossZ, from)) / whole
        : float3(0.0);

    float3 facing = float3(dot(x, stands.facing), dot(y, stands.facing), dot(z, stands.facing));

    within.facing = any(facing != 0.0) ? normalize(facing) : float3(0.0);

    return within;
}

OfOneMesh treeOf(Instance instance)
{
    OfOneMesh tree;

    tree.heaped = instance.boughs;
    tree.deep = heap[tree.heaped + WORDS_OF_A_BOUGH - 1];

    return tree;
}

Stands amongAllLights(Stands stands)
{
    return Stands.at(stands.place + frame.eyeFromTheBoughs, stands.facing);
}

public struct Picked
{
    public uint triangle;
    public float share;
};

public Picked pickedByItsArea(Instance instance, float chance)
{
    OfOneMesh tree = treeOf(instance);
    Picked picked;
    uint index = 1;

    picked.triangle = tree.bough(index).what;
    picked.share = 1.0;

    for (uint level = 0; level < tree.levels(); level++)
    {
        Bough one = tree.bough(index * BOUGHS_OF_A_PAIR);
        Bough other = tree.bough(index * BOUGHS_OF_A_PAIR + 1);
        float both = one.power + other.power;

        if (!(both > 0.0))
        {
            picked.share = 0.0;

            return picked;
        }

        float share = one.power / both;
        bool isOne = chance < share;

        chance = min(isOne ? chance / share : (chance - share) / (1.0 - share), JUST_BELOW_ONE);
        picked.share *= isOne ? share : 1.0 - share;
        picked.triangle = isOne ? one.what : other.what;
        index = index * BOUGHS_OF_A_PAIR + (isOne ? 0 : 1);
    }

    return picked;
}

public Drawn drawnFor(Stands stands, float chance, float another)
{
    OfAllLights all;
    Climbed leaf = climbed(all, amongAllLights(stands), chance);
    Drawn drawn;

    drawn.instance = NO_LIGHT;
    drawn.triangle = 0;
    drawn.lamp = NO_LIGHT;
    drawn.share = leaf.what == NO_LIGHT ? 0.0 : leaf.share;

    if (drawn.share <= 0.0)
    {
        return drawn;
    }

    if ((leaf.what & A_LAMP) != 0)
    {
        drawn.lamp = numberOfTheLamp(leaf.what);

        return drawn;
    }

    Instance instance = instances[leaf.what];
    Climbed within = climbed(treeOf(instance), seenFromWithin(instance, stands), another);

    drawn.instance = leaf.what;
    drawn.triangle = within.what;
    drawn.share = within.what == NO_LIGHT ? 0.0 : drawn.share * within.share;

    return drawn;
}

public Drawn drawnWhicheverWayItFaces(float3 place, float chance, float another)
{
    OfAllLightsWhicheverWayTheyFace all;
    Climbed leaf = climbed(all, amongAllLights(Stands.at(place, float3(0.0))), chance);
    Drawn drawn;

    drawn.instance = NO_LIGHT;
    drawn.triangle = 0;
    drawn.lamp = NO_LIGHT;
    drawn.share = leaf.what == NO_LIGHT ? 0.0 : leaf.share;

    if (drawn.share <= 0.0)
    {
        return drawn;
    }

    if ((leaf.what & A_LAMP) != 0)
    {
        drawn.lamp = numberOfTheLamp(leaf.what);

        return drawn;
    }

    Picked picked = pickedByItsArea(instances[leaf.what], another);

    drawn.instance = leaf.what;
    drawn.triangle = picked.triangle;
    drawn.share *= picked.share;

    return drawn;
}

public float shareOfTheTriangle(Instance instance, uint triangle, Stands stands)
{
    OfAllLights all;
    OfOneMesh tree = treeOf(instance);
    uint slots = tree.heaped + (BOUGHS_OF_A_PAIR << tree.deep) * WORDS_OF_A_BOUGH;

    return shareOfTheSlot(all, amongAllLights(stands), instance.slotAmongTheBoughs & ~SHINES_AS_A_LAMP)
        * shareOfTheSlot(tree, seenFromWithin(instance, stands), heap[slots + triangle]);
}
