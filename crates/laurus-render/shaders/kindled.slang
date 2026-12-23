import shared.drawing;
import shared.gleam;
import shared.lighting;
import shared.scattering;
import shared.shape;
import shared.shedding;
import shared.slots;
import shared.viewed;
import shared.world;

static const uint THREADS = 64;
static const uint SPOTS_A_THREAD = 2;
static const uint SPOTS = THREADS * SPOTS_A_THREAD;
static const uint STEPS_TO_AN_AXIS = 8;
static const float2 TURNS_OF_A_SPOT = float2(0.754877666, 0.569840296);
static const float SHARE_SEEN_OF_WHAT_IS_CLOSED = 0.45;
static const float LEAST_LIGHT = 1e-12;

struct Summed
{
    float3 light;
    float area;
    float3 squares;
    float strength;
    float3 aside;
    float3 facing;
};

[[vk::binding(20, 0)]] StructuredBuffer<Lamp> unlit;
[[vk::binding(21, 0)]] StructuredBuffer<Kindling> kindlings;
[[vk::binding(22, 0)]] RWStructuredBuffer<Lamp> kindled;

groupshared Summed sums[THREADS];

Summed nothingSummed()
{
    Summed summed;

    summed.light = 0.0;
    summed.area = 0.0;
    summed.squares = 0.0;
    summed.strength = 0.0;
    summed.aside = 0.0;
    summed.facing = 0.0;

    return summed;
}

Summed together(Summed one, Summed other)
{
    one.light += other.light;
    one.area += other.area;
    one.squares += other.squares;
    one.strength += other.strength;
    one.aside += other.aside;
    one.facing += other.facing;

    return one;
}

Summed spotOf(Kindling kindling, float3 middle, uint spot)
{
    Instance instance = instances[kindling.instance];
    Picked picked = pickedByItsArea(instance, (float(spot) + 0.5) / float(SPOTS));
    Summed summed = nothingSummed();

    if (picked.share <= 0.0)
    {
        return summed;
    }

    uint3 corners = cornersOf(instance, picked.triangle);
    float3 a = placed(instance.worldFromGrid, gridPlace(instance.corners, corners.x));
    float3 b = placed(instance.worldFromGrid, gridPlace(instance.corners, corners.y));
    float3 c = placed(instance.worldFromGrid, gridPlace(instance.corners, corners.z));
    float2 two = frac(0.5 + TURNS_OF_A_SPOT * float(spot + 1));
    float root = sqrt(two.x);
    float3 weights = float3(1.0 - root, root * (1.0 - two.y), root * two.y);
    float3 place = a * weights.x + b * weights.y + c * weights.z;

    if (abs(dot(place - middle, kindling.along)) > kindling.reaches)
    {
        return summed;
    }

    float2 at = textureAt(instance, corners.x) * weights.x
        + textureAt(instance, corners.y) * weights.y
        + textureAt(instance, corners.z) * weights.z;
    float3 glow = glowOf(
        materials[instance.material],
        Laying.onATriangle(instance, picked.triangle, weights.yz, at, reachOf(0.0)));
    float3 spanned = cross(b - a, c - a);
    float doubled = max(length(spanned), 1e-20);
    float3 facing = spanned / doubled;

    summed.area = doubled * 0.5 / (picked.share * float(SPOTS));
    summed.light = glow * summed.area;

    float strength = luminance(summed.light);

    summed.strength = strength;
    summed.squares = facing * facing * strength;
    summed.aside = facing.yzx * facing.zxy * strength;
    summed.facing = facing * strength;

    return summed;
}

float3 turnedThrough(Summed summed, float3 along)
{
    float3 squares = summed.squares;
    float3 aside = summed.aside;

    return float3(
        squares.x * along.x + aside.z * along.y + aside.y * along.z,
        aside.z * along.x + squares.y * along.y + aside.x * along.z,
        aside.y * along.x + aside.x * along.y + squares.z * along.z);
}

float3 longestAxis(Summed summed, bool ofTheShortest)
{
    float3 along = normalize(float3(0.577, 0.601, 0.553));

    for (uint step = 0; step < STEPS_TO_AN_AXIS; step++)
    {
        float3 turned = turnedThrough(summed, along);

        turned = ofTheShortest ? along * summed.strength - turned : turned;
        along = dot(turned, turned) > 0.0 ? normalize(turned) : along;
    }

    return along;
}

Lamp kindledAs(Lamp lamp, Summed summed)
{
    lamp.glows = 1;
    lamp.candela = 0.0;

    if (summed.strength <= LEAST_LIGHT)
    {
        return lamp;
    }

    summed.squares /= summed.strength;
    summed.aside /= summed.strength;
    summed.facing /= summed.strength;
    summed.strength = 1.0;

    float3 longest = longestAxis(summed, false);
    float3 shortest = longestAxis(summed, true);
    float most = dot(longest, turnedThrough(summed, longest));
    float least = dot(shortest, turnedThrough(summed, shortest));
    float between = max(1.0 - most - least, 0.0);
    bool isFlat = most - between >= between - least;
    float open = saturate(length(summed.facing));
    float seen = lerp(SHARE_SEEN_OF_WHAT_IS_CLOSED, 1.0, open);
    float squared = summed.area * seen * sqrt(most) / PI;

    lamp.radius = sqrt(squared);
    lamp.candela = summed.light * seen;
    lamp.toward = isFlat ? longest : shortest;
    lamp.along = max(isFlat ? most : least, 0.0);
    lamp.across = max((1.0 - lamp.along) * 0.5, 0.0);
    lamp.spanned = squared * saturate(most - between);

    return lamp;
}

[shader("compute")]
[numthreads(THREADS, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint number = numberOf(group);
    uint count;
    uint stride;

    kindlings.GetDimensions(count, stride);

    if (number >= count)
    {
        return;
    }

    Lamp lamp = unlit[number];
    Kindling kindling = kindlings[number];
    bool glows = kindling.instance != NOTHING_KINDLED;
    Summed summed = nothingSummed();

    for (uint one = 0; one < SPOTS_A_THREAD && glows; one++)
    {
        summed = together(summed, spotOf(kindling, lamp.position, thread * SPOTS_A_THREAD + one));
    }

    sums[thread] = summed;

    GroupMemoryBarrierWithGroupSync();

    if (thread != 0)
    {
        return;
    }

    for (uint other = 1; other < THREADS && glows; other++)
    {
        summed = together(summed, sums[other]);
    }

    kindled[number] = glows ? kindledAs(lamp, summed) : lamp;
}
