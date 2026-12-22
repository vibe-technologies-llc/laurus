import shared.shape;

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
static const uint ACROSS = 1 << 16;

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

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint corner = thread.y * ACROSS + thread.x;

    if (thread.x >= ACROSS || corner >= bend.corners)
    {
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
