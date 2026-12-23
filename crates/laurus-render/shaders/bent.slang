import shared.rings;
import shared.shape;
import shared.surf;
import shared.swelling;

struct Bend
{
    float4 rest;
    float4 bent;
    uint corners;
    uint from;
    uint holds;
    uint into;
    uint firstJoint;
    uint joints;
    uint firstWeighed;
    uint weighed;
    uint firstRigid;
    float keepsVolume;
    uint indices;
    uint restingTree;
    uint tree;
    uint levels;
    uint climbsFrom;
    uint swell;
};

struct Box
{
    float3 least;
    float3 most;
    float power;
};

struct Joint
{
    float3x4 moves;
};

struct Weighed
{
    uint blocks;
    uint firstBlock;
    uint manyBlocks;
    uint shifts;
    float place;
    float normal;
    float turn;
};

struct Rigid
{
    float4 turn;
    float4 along;
    float3x4 stretch;
};

struct Shift
{
    float3 place;
    float3 normal;
    float turn;
};

[[vk::binding(0, 0)]] RWStructuredBuffer<uint> heap;
[[vk::binding(1, 0)]] StructuredBuffer<Joint> joints;
[[vk::binding(2, 0)]] StructuredBuffer<Weighed> weighed;
[[vk::binding(3, 0)]] StructuredBuffer<Rigid> rigids;
[[vk::binding(4, 0)]] StructuredBuffer<Swell> swells;
[[vk::binding(5, 0)]] StructuredBuffer<float> lines;
[[vk::binding(6, 0)]] StructuredBuffer<float4> trains;
[[vk::binding(7, 0)]] StructuredBuffer<Ringed> ringed;
[[vk::binding(8, 0)]] StructuredBuffer<float4> ringsBefore;
[[vk::binding(9, 0)]] StructuredBuffer<float4> ringsNow;
[[vk::push_constant]] Bend bend;

static const float STEPS = 32767.0;
static const float WHOLE = 65535.0;
static const uint WORDS_OF_A_CORNER = 5;
static const uint WORDS_OF_A_HOLD = 4;
static const uint WORDS_OF_A_SHIFT = 3;
static const uint WORDS_OF_A_BLOCK = 2;
static const uint CORNERS_OF_A_BLOCK = 32;
static const float LEAST_LEFT_OF_A_TURN = 1e-4;
static const uint NOT_HELD = 0xffffffff;
static const float STEPS_OF_TWELVE_BITS = 2047.0;
static const uint WORDS_OF_A_BOUGH = 8;
static const uint WHAT_OF_A_BOUGH = 7;
static const uint LEVELS_AT_ONCE = 6;
static const uint THREADS = 1 << LEVELS_AT_ONCE;
static const uint GROUPS_OF_A_ROW = 1 << 10;
static const uint NOTHING = 0xffffffff;
static const uint BENDS_CORNERS = 0xffffffff;
static const float ALL_WAYS = -1.0;
static const uint ACROSS = 1 << 16;
static const uint BENT_BY_JOINTS = 0xffffffff;
static const uint IS_OF_RINGS = 0xfffffffe;
static const float RINGS_FADE_FROM = 0.5;
static const float RINGS_ARE_LOST_AT = 1.0;
static const uint NOWHERE = 0xffffffff;

groupshared Box boxes[2 * THREADS];

float unstepped(uint word, uint shift)
{
    return max(float(int(word << (16 - shift)) >> 16) / STEPS, -1.0);
}

uint stepped(float part)
{
    return uint(int(round(clamp(part, -1.0, 1.0) * STEPS))) & 0xffff;
}

uint paired(float first, float second)
{
    return stepped(first) | (stepped(second) << 16);
}

float ofTwelveBits(uint word, uint shift)
{
    return float(int(word << (20 - shift)) >> 20) / STEPS_OF_TWELVE_BITS;
}

Shift shiftOf(uint corner)
{
    uint block = corner / CORNERS_OF_A_BLOCK;
    uint bit = 1u << (corner % CORNERS_OF_A_BLOCK);
    Shift all;

    all.place = float3(0.0);
    all.normal = float3(0.0);
    all.turn = 0.0;

    for (uint index = 0; index < bend.weighed; index++)
    {
        Weighed one = weighed[bend.firstWeighed + index];
        uint within = block - one.firstBlock;

        if (within >= one.manyBlocks)
        {
            continue;
        }

        uint held = heap[one.blocks + within * WORDS_OF_A_BLOCK];

        if ((held & bit) == 0)
        {
            continue;
        }

        uint before = heap[one.blocks + within * WORDS_OF_A_BLOCK + 1] + countbits(held & (bit - 1));
        uint at = one.shifts + before * WORDS_OF_A_SHIFT;
        uint3 words = uint3(heap[at], heap[at + 1], heap[at + 2]);
        uint leaning = (words.y >> 16) | (words.z << 16);

        all.place += one.place
            * float3(unstepped(words.x, 0), unstepped(words.x, 16), unstepped(words.y, 0));
        all.normal += one.normal
            * float3(
                ofTwelveBits(leaning, 0),
                ofTwelveBits(leaning, 12),
                ofTwelveBits(words.z, 8));
        all.turn += one.turn * ofTwelveBits(words.z, 20);
    }

    return all;
}

float3x4 turnedBetween(uint held[4], uint shares[4], float3x4 straight)
{
    float4 first = rigids[bend.firstRigid + min(held[0], bend.joints - 1)].turn;
    float4 turn = float4(0.0);
    float4 along = float4(0.0);
    float3x4 stretch = float3x4(0.0);

    for (uint pull = 0; pull < 4; pull++)
    {
        if (shares[pull] == 0)
        {
            continue;
        }

        Rigid rigid = rigids[bend.firstRigid + min(held[pull], bend.joints - 1)];
        float share = float(shares[pull]) / WHOLE;
        float side = dot(first, rigid.turn) < 0.0 ? -share : share;

        turn += rigid.turn * side;
        along += rigid.along * side;
        stretch += rigid.stretch * share;
    }

    float whole = length(turn);

    if (whole < LEAST_LEFT_OF_A_TURN)
    {
        return straight;
    }

    turn /= whole;
    along /= whole;

    float3 axis = turn.xyz;
    float3 went = 2.0 * (turn.w * along.xyz - along.w * axis + cross(axis, along.xyz));
    float3 twice = axis * 2.0;
    float3x3 turned = float3x3(
        1.0 - twice.y * axis.y - twice.z * axis.z,
        twice.x * axis.y - twice.z * turn.w,
        twice.x * axis.z + twice.y * turn.w,
        twice.x * axis.y + twice.z * turn.w,
        1.0 - twice.x * axis.x - twice.z * axis.z,
        twice.y * axis.z - twice.x * turn.w,
        twice.x * axis.z - twice.y * turn.w,
        twice.y * axis.z + twice.x * turn.w,
        1.0 - twice.x * axis.x - twice.y * axis.y);
    float3x4 round = mul(turned, stretch);

    round[0].w += went.x;
    round[1].w += went.y;
    round[2].w += went.z;

    return straight + (round - straight) * bend.keepsVolume;
}

float3x4 movesOf(uint corner)
{
    if (bend.holds == NOT_HELD)
    {
        return joints[bend.firstJoint].moves;
    }

    uint at = bend.holds + corner * WORDS_OF_A_HOLD;
    uint4 words = uint4(heap[at], heap[at + 1], heap[at + 2], heap[at + 3]);
    uint held[4] = { words.x & 0xffff, words.x >> 16, words.y & 0xffff, words.y >> 16 };
    uint shares[4] = { words.z & 0xffff, words.z >> 16, words.w & 0xffff, words.w >> 16 };
    float3x4 moves = float3x4(0.0);

    for (uint pull = 0; pull < 4; pull++)
    {
        if (shares[pull] > 0)
        {
            uint joint = bend.firstJoint + min(held[pull], bend.joints - 1);

            moves += joints[joint].moves * (float(shares[pull]) / WHOLE);
        }
    }

    if (bend.keepsVolume > 0.0)
    {
        return turnedBetween(held, shares, moves);
    }

    return moves;
}

uint turnOf(float3 normal, float3 tangent, float handed)
{
    float3 first;
    float3 second;

    across(normal, first, second);

    float2 along = float2(dot(tangent, first), dot(tangent, second));
    float angle = any(along != 0.0) ? atan2(along.y, along.x) : 0.0;
    float turn = round(1.0 + saturate((angle + PI) / (2.0 * PI)) * (STEPS - 1.0));

    return uint(int(turn * handed)) & 0xffff;
}

void standsAt(uint into, uint corner, float2 at, float3 stepsOff)
{
    uint word = into + corner * WORDS_OF_A_CORNER;
    float2 fold = folded(float3(0.0, 1.0, 0.0));

    heap[word] = paired(stepsOff.x, stepsOff.y);
    heap[word + 1] = stepped(stepsOff.z)
        | (turnOf(float3(0.0, 1.0, 0.0), float3(1.0, 0.0, 0.0), 1.0) << 16);
    heap[word + 2] = paired(fold.x, fold.y);
    heap[word + 3] = asuint(at.x);
    heap[word + 4] = asuint(at.y);
}

float3 ringAt(uint at)
{
    return lerp(ringsBefore[at].xyz, ringsNow[at].xyz, ringed[0].share);
}

float ringsHeldBetween(float between)
{
    return 1.0 - smoothstep(RINGS_FADE_FROM, RINGS_ARE_LOST_AT, between);
}

float ringsNowOver(float2 place, float between)
{
    float held = ringsHeldBetween(between);

    if (ringed[0].areThere == 0 || held <= 0.0)
    {
        return 0.0;
    }

    RingsAbout about = ringsAbout(ringed[0].cell, ringed[0].aside, place);
    float height = 0.0;

    for (uint one = 0; one < 4; one++)
    {
        height += about.weighs[one] * ringAt(about.at[one]).x;
    }

    return height * about.there * held;
}

float ringsBeforeOver(float2 place, float between)
{
    float held = ringsHeldBetween(between);

    if (ringed[0].before == NO_RINGS || held <= 0.0)
    {
        return 0.0;
    }

    RingsAbout about = ringsAbout(ringed[0].cellBefore, ringed[0].asideBefore, place);
    float height = 0.0;

    for (uint one = 0; one < 4; one++)
    {
        height += about.weighs[one]
            * unpackHalf2x16ToFloat(heap[ringed[0].before + about.at[one] * WORDS_OF_A_RING]).x;
    }

    return height * about.there * held;
}

void ringsAt(uint number)
{
    int2 cell = int2(number % RINGS_ACROSS, number / RINGS_ACROSS);
    float3 here = ringAt(number);
    float2 slope = float2(
        ringAt(wrapped(cell + int2(1, 0))).x - ringAt(wrapped(cell - int2(1, 0))).x,
        ringAt(wrapped(cell + int2(0, 1))).x - ringAt(wrapped(cell - int2(0, 1))).x)
        / (2.0 * METRES_OF_A_RING);
    uint into = bend.into + number * WORDS_OF_A_RING;

    heap[into] = packHalf2x16(here.xz);
    heap[into + 1] = packHalf2x16(slope);
}

uint shoreUnder(uint shore, float2 fromTheMiddle)
{
    if (heap[shore] != IS_IN_TILES)
    {
        return shore;
    }

    Tiles tiles = Tiles(heap[shore + 1], heap[shore + 2], heap[shore + 3], heap[shore + 4], heap[shore + 5]);
    uint lies = tiles.reach(fromTheMiddle)
        ? heap[shore + WORDS_BEFORE_THE_TILES + tiles.under(fromTheMiddle)]
        : NO_TILE;

    return lies == NO_TILE ? NO_SHORE : shore + lies;
}

Shored shoredAt(uint coast, float2 fromTheMiddle)
{
    uint shore = shoreUnder(coast, fromTheMiddle);

    if (shore == NO_SHORE)
    {
        return Shored.open();
    }

    Along along = Along(
        Shoreline.read(
            heap[shore],
            heap[shore + 1],
            heap[shore + 2],
            heap[shore + 3],
            heap[shore + 4]),
        fromTheMiddle);
    Shored shored = {};

    for (uint one = 0; one < 4; one++)
    {
        uint at = shore + WORDS_OF_A_SHORE + along.at[one] * WORDS_SHORED;

        shored.adds(uint3(heap[at], heap[at + 1], heap[at + 2]), along.weighs[one]);
    }

    return shored;
}

float heightOfTheSea(
    uint frame,
    float2 place,
    float strength,
    float between,
    bool isAshore,
    float2 fromTheMiddle,
    Shored shored)
{
    uint first = frame * TRAINS_OF_A_FRAME;
    float height = heightOfTheWaves(
        trains,
        first,
        place,
        strength,
        between,
        isAshore ? shored.deep : EVERYWHERE_DEEP);

    if (!isAshore)
    {
        return height;
    }

    float4 rollers[MOST_ROLLERS];
    float4 blows = trains[first + MOST_WAVES + MOST_ROLLERS];
    Blowing blowing;

    for (uint number = 0; number < MOST_ROLLERS; number++)
    {
        rollers[number] = trains[first + MOST_WAVES + number];
    }

    blowing.windward = blows.xy;
    blowing.gusts = blows.z;
    blowing.strength = strength;

    return height + surgedAt(rollers, blowing, shored, fromTheMiddle, between, 0.0).height;
}

void swellsAt(uint corner)
{
    Swell swell = swells[bend.swell];
    uint2 line = uint2(corner % swell.linesAcross, corner / swell.linesAcross);
    float2 at = float2(
        lines[swell.firstLine + line.x],
        lines[swell.firstLine + swell.linesAcross + line.y]);
    float2 off = round(at / swell.half * STEPS) / STEPS;

    at = off * swell.half;

    float2 fromTheMiddle = swell.right * at.x + swell.down * at.y;
    float2 place = swell.fromTheEye + fromTheMiddle;
    float between = swell.apartAt(at);
    bool isAshore = swell.shore != NO_SHORE;
    Shored shored = {};

    if (isAshore)
    {
        shored = shoredAt(swell.shore, fromTheMiddle);
    }

    float height = heightOfTheSea(0, place, swell.strength, between, isAshore, fromTheMiddle, shored)
        + ringsNowOver(place, between);

    standsAt(bend.into, corner, at, float3(off.x, height / swell.high, off.y));

    if (swell.intoBefore == NOWHERE)
    {
        return;
    }

    float before = heightOfTheSea(
        1,
        place,
        swell.strengthBefore,
        between,
        isAshore,
        fromTheMiddle,
        shored)
        + ringsBeforeOver(place, between);

    standsAt(swell.intoBefore, corner, at, float3(off.x, before / swell.highBefore, off.y));
}

Box bare()
{
    Box box;

    box.least = float3(0.0);
    box.most = float3(0.0);
    box.power = 0.0;

    return box;
}

Box around(Box one, Box other)
{
    if (one.power <= 0.0)
    {
        return other;
    }

    if (other.power <= 0.0)
    {
        return one;
    }

    one.least = min(one.least, other.least);
    one.most = max(one.most, other.most);
    one.power += other.power;

    return one;
}

float3 bentPlaceOf(uint corner)
{
    uint at = bend.into + corner * WORDS_OF_A_CORNER;

    return float3(unstepped(heap[at], 0), unstepped(heap[at], 16), unstepped(heap[at + 1], 0));
}

Box boxOfTheTriangle(uint triangle)
{
    uint first = bend.indices + triangle * 3;
    float3 a = bentPlaceOf(heap[first]);
    float3 b = bentPlaceOf(heap[first + 1]);
    float3 c = bentPlaceOf(heap[first + 2]);
    Box box;

    box.least = min(a, min(b, c));
    box.most = max(a, max(b, c));
    box.power = length(cross(b - a, c - a)) * 0.5;

    return box;
}

Box keptIn(uint node)
{
    uint at = bend.tree + node * WORDS_OF_A_BOUGH;
    Box box;

    box.least = asfloat(uint3(heap[at], heap[at + 1], heap[at + 2]));
    box.most = asfloat(uint3(heap[at + 3], heap[at + 4], heap[at + 5]));
    box.power = asfloat(heap[at + 6]);

    return box;
}

void keepsForTheNextStep(uint node, Box box)
{
    uint at = bend.tree + node * WORDS_OF_A_BOUGH;

    for (uint axis = 0; axis < 3; axis++)
    {
        heap[at + axis] = asuint(box.least[axis]);
        heap[at + 3 + axis] = asuint(box.most[axis]);
    }

    heap[at + 6] = asuint(box.power);
}

void writes(uint node, Box box, uint what)
{
    uint at = bend.tree + node * WORDS_OF_A_BOUGH;
    float3 centre = (box.least + box.most) * 0.5;

    heap[at] = asuint(centre.x);
    heap[at + 1] = asuint(centre.y);
    heap[at + 2] = asuint(centre.z);
    heap[at + 3] = asuint(length(box.most - box.least) * 0.5);
    heap[at + 4] = asuint(box.power);
    heap[at + 5] = 0;
    heap[at + 6] = asuint(ALL_WAYS);
    heap[at + WHAT_OF_A_BOUGH] = what;
}

void climbs(uint thread, uint group)
{
    uint depth = bend.climbsFrom;
    uint levels = min(depth, LEVELS_AT_ONCE);
    uint wide = 1u << levels;
    bool isOfTriangles = depth == bend.levels;

    if (thread < wide)
    {
        uint node = (1u << depth) + (group << levels) + thread;
        uint what = bend.levels;
        Box box;

        if (isOfTriangles)
        {
            uint slot = node - (1u << depth);

            what = heap[bend.restingTree + node * WORDS_OF_A_BOUGH + WHAT_OF_A_BOUGH];
            box = bare();

            if (what != NOTHING)
            {
                uint slots = (2u << bend.levels) * WORDS_OF_A_BOUGH;

                box = boxOfTheTriangle(what);
                heap[bend.tree + slots + what] = slot;
            }
        }
        else
        {
            box = keptIn(node);
        }

        writes(node, box, what);
        boxes[wide + thread] = box;
    }

    if (thread == 0 && group == 0 && isOfTriangles)
    {
        writes(0, bare(), bend.levels);
    }

    for (uint up = 1; up <= LEVELS_AT_ONCE; up++)
    {
        GroupMemoryBarrierWithGroupSync();

        if (up > levels || thread >= (wide >> up))
        {
            continue;
        }

        uint within = (wide >> up) + thread;
        uint node = (1u << (depth - up)) + (group << (levels - up)) + thread;
        Box box = around(boxes[within * 2], boxes[within * 2 + 1]);

        boxes[within] = box;

        if (up == levels && depth > levels)
        {
            keepsForTheNextStep(node, box);
        }
        else
        {
            writes(node, box, bend.levels);
        }
    }
}

[shader("compute")]
[numthreads(THREADS, 1, 1)]
void computeMain(
    uint3 thread : SV_DispatchThreadID,
    uint3 group : SV_GroupID,
    uint within : SV_GroupIndex)
{
    if (bend.climbsFrom != BENDS_CORNERS)
    {
        climbs(within, group.y * GROUPS_OF_A_ROW + group.x);

        return;
    }

    uint corner = thread.y * ACROSS + thread.x;

    if (thread.x >= ACROSS || corner >= bend.corners)
    {
        return;
    }

    if (bend.swell == IS_OF_RINGS)
    {
        ringsAt(corner);

        return;
    }

    if (bend.swell != BENT_BY_JOINTS)
    {
        swellsAt(corner);

        return;
    }

    uint from = bend.from + corner * WORDS_OF_A_CORNER;
    uint into = bend.into + corner * WORDS_OF_A_CORNER;
    uint places = heap[from];
    uint turns = heap[from + 1];
    uint folds = heap[from + 2];
    Shift shift = shiftOf(corner);
    float3x4 moves = movesOf(corner);
    float3x3 turned = float3x3(moves[0].xyz, moves[1].xyz, moves[2].xyz);
    float3 place = float3(unstepped(places, 0), unstepped(places, 16), unstepped(turns, 0));
    float3 normal = unfolded(float2(unstepped(folds, 0), unstepped(folds, 16)));
    float turn = float(int(turns) >> 16);
    float angle = (abs(turn) - 1.0) / (STEPS - 1.0) * 2.0 * PI - PI;
    float3 first;
    float3 second;

    across(normal, first, second);

    float3 along = first * cos(angle) + second * sin(angle);
    float3 leaning = normal + shift.normal;

    normal = dot(leaning, leaning) > 0.0 ? normalize(leaning) : normal;
    along -= normal * dot(along, normal);
    along = dot(along, along) > 0.0 ? normalize(along) : first;
    along = along * cos(shift.turn) + cross(normal, along) * sin(shift.turn);

    float3 tangent = mul(turned, along);
    float3 alongX = float3(turned[0].x, turned[1].x, turned[2].x);
    float3 alongY = float3(turned[0].y, turned[1].y, turned[2].y);
    float3 alongZ = float3(turned[0].z, turned[1].z, turned[2].z);
    float mirrored = signed(dot(cross(alongX, alongY), alongZ));
    float3 facing = (cross(alongY, alongZ) * normal.x
        + cross(alongZ, alongX) * normal.y
        + cross(alongX, alongY) * normal.z) * mirrored;

    normal = dot(facing, facing) > 0.0 ? normalize(facing) : normal;
    place = mul(moves, float4(bend.rest.xyz + place * bend.rest.w + shift.place, 1.0));
    place = (place - bend.bent.xyz) / bend.bent.w;

    float2 fold = folded(normal);

    heap[into] = paired(place.x, place.y);
    heap[into + 1] = stepped(place.z) | (turnOf(normal, tangent, signed(turn) * mirrored) << 16);
    heap[into + 2] = paired(fold.x, fold.y);
    heap[into + 3] = heap[from + 3];
    heap[into + 4] = heap[from + 4];
}
