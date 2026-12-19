module world;

import generated.colour;
import shared.viewed;
import shared.shape;

public static const uint NO_TEXTURE = 0xffffffff;
public static const uint NO_LIGHT = 0xffffffff;
public static const uint A_LAMP = 0x80000000;
public static const uint IS_BENT = 0x80000000;
public static const uint SPECULAR_AND_GLOSS = 1;
public static const uint ROUGHNESS_IN_GREEN = 2;
public static const uint CUT_BELOW = 4;
public static const uint CUT_BY_CHANCE = 8;
public static const uint IN_BT709 = 16;
public static const uint IN_DISPLAY_P3 = 32;
public static const uint SOLID = 64;

static const float STEPS = 32767.0;
static const uint WORDS_OF_A_CORNER = 5;

public struct Instance
{
    public float3x4 worldFromGrid;
    public float3x4 worldFromGridBefore;
    public uint corners;
    public uint cornersBefore;
    public uint indices;
    public uint material;
    public uint firstLight;
    public uint boughs;
    public uint slotAmongTheBoughs;
};

public struct Material
{
    public float4 colour;
    public float3 surface;
    public float gloss;
    public float3 glow;
    public float relief;
    public float cutBelow;
    public float transmission;
    public uint colourTexture;
    public uint surfaceTexture;
    public uint glowTexture;
    public uint reliefTexture;
    public uint flags;
    public uint nothing;
    public float3 absorbed;
    public float reflects;
};

[[vk::binding(1, 0)]] public StructuredBuffer<uint> heap;
[[vk::binding(2, 0)]] public StructuredBuffer<Instance> instances;
[[vk::binding(3, 0)]] public StructuredBuffer<Material> materials;
[[vk::binding(4, 0)]] public SamplerState repeated;
[[vk::binding(0, 1)]] public Texture2D<float4> textures[];

public struct Corner
{
    public float3 position;
    public float3 normal;
    public float3 tangent;
    public float handed;
    public float2 at;
};

public struct Triangle
{
    public Corner corners[3];
};

public struct Reached
{
    public float3 place;
    public float3 facing;
    public float3 normal;
    public float3 tangent;
    public float handed;
    public float2 at;
    public float texelsAcross;
    public float3 bulgeOver;
    public float3 bulgeUnder;
};

public struct Reach
{
    public float2 over;
    public float2 under;
    public float level;
};

public struct Stands
{
    public float3 place;
    public float3 facing;

    public static Stands at(float3 place, float3 facing)
    {
        Stands stands;

        stands.place = place;
        stands.facing = facing;

        return stands;
    }
};

public struct Surface
{
    public float3 place;
    public float3 facing;
    public float3 normal;
    public float3 diffuse;
    public float3 specular;
    public float roughness;
    public float3 glow;
    public float transmission;
    public bool solid;
    public bool within;
    public float3 absorbed;
    public float bulge;

    [mutating]
    public void transmitsAs(float packed)
    {
        float held = abs(packed);

        solid = held > 1.0;
        within = packed < 0.0;
        transmission = solid ? held - 1.0 : held;
    }

    public bool mayReach(float3 toward)
    {
        return bulge > 0.0 || dot(toward, facing) > 0.0;
    }

    public bool mayBeLitFrom(float3 toward)
    {
        return !within && mayReach(toward);
    }

    public Stands stands()
    {
        return Stands.at(place, facing);
    }

    public float3 leftFrom(bool throughIt)
    {
        return throughIt
            ? pushedOff(place, -facing)
            : pushedOff(place + facing * bulge, facing);
    }
};

public float transmissionOf(Surface surface)
{
    return (surface.solid ? 1.0 + surface.transmission : surface.transmission) * (surface.within ? -1.0 : 1.0);
}

float stepped(uint word, uint shift)
{
    return max(float(int(word << (16 - shift)) >> 16) / STEPS, -1.0);
}

public float3 gridPlace(uint corners, uint index)
{
    uint at = corners + index * WORDS_OF_A_CORNER;
    uint first = heap[at];

    return float3(stepped(first, 0), stepped(first, 16), stepped(heap[at + 1], 0));
}

public float2 textureAt(uint corners, uint index)
{
    uint at = corners + index * WORDS_OF_A_CORNER;

    return float2(asfloat(heap[at + 3]), asfloat(heap[at + 4]));
}

public uint3 cornersOf(Instance instance, uint triangle)
{
    uint at = instance.indices + triangle * 3;

    return uint3(heap[at], heap[at + 1], heap[at + 2]);
}

Corner cornerOf(Instance instance, uint index)
{
    uint at = instance.corners + index * WORDS_OF_A_CORNER;
    uint turns = heap[at + 1];
    uint normal = heap[at + 2];
    float turn = float(int(turns) >> 16);
    float angle = (abs(turn) - 1.0) / (STEPS - 1.0) * 2.0 * PI - PI;
    float3 first;
    float3 second;
    Corner corner;

    corner.position = gridPlace(instance.corners, index);
    corner.normal = unfolded(float2(stepped(normal, 0), stepped(normal, 16)));

    across(corner.normal, first, second);

    corner.tangent = first * cos(angle) + second * sin(angle);
    corner.handed = signed(turn);
    corner.at = textureAt(instance.corners, index);

    return corner;
}

public Triangle triangleOf(Instance instance, uint triangle)
{
    uint3 corners = cornersOf(instance, triangle);
    Triangle read;

    read.corners[0] = cornerOf(instance, corners.x);
    read.corners[1] = cornerOf(instance, corners.y);
    read.corners[2] = cornerOf(instance, corners.z);

    return read;
}

public float3 placed(float3x4 transform, float3 position)
{
    return mul(transform, float4(position, 1.0));
}

float3 bulgeOf(float3 place, float3 corners[3], float3 normals[3], float3 weights, float side)
{
    float3 bulge = 0.0;

    for (uint corner = 0; corner < 3; corner++)
    {
        float under = min(dot(place - corners[corner], normals[corner]) * side, 0.0);

        bulge -= normals[corner] * (under * side * weights[corner]);
    }

    return bulge;
}

public Reached reachedIn(Instance instance, Triangle triangle, float2 between)
{
    float3 weights = float3(1.0 - between.x - between.y, between);
    float3x4 transform = instance.worldFromGrid;
    float3 alongX = float3(transform[0][0], transform[1][0], transform[2][0]);
    float3 alongY = float3(transform[0][1], transform[1][1], transform[2][1]);
    float3 alongZ = float3(transform[0][2], transform[1][2], transform[2][2]);
    float mirrored = signed(dot(cross(alongX, alongY), alongZ));
    float3 a = placed(transform, triangle.corners[0].position);
    float3 b = placed(transform, triangle.corners[1].position);
    float3 c = placed(transform, triangle.corners[2].position);
    float3 spanned = cross(b - a, c - a);
    float3x3 turned = float3x3(
        cross(alongY, alongZ) * mirrored,
        cross(alongZ, alongX) * mirrored,
        cross(alongX, alongY) * mirrored);
    float3 corners[3] = { a, b, c };
    float3 normals[3] = {
        normalize(mul(triangle.corners[0].normal, turned)),
        normalize(mul(triangle.corners[1].normal, turned)),
        normalize(mul(triangle.corners[2].normal, turned)) };
    float3 normal = normals[0] * weights.x + normals[1] * weights.y + normals[2] * weights.z;
    float3 tangent = triangle.corners[0].tangent * weights.x
        + triangle.corners[1].tangent * weights.y
        + triangle.corners[2].tangent * weights.z;
    float2 over = triangle.corners[1].at - triangle.corners[0].at;
    float2 under = triangle.corners[2].at - triangle.corners[0].at;
    float area = max(length(spanned), 1e-20);
    Reached reached;

    reached.place = a * weights.x + b * weights.y + c * weights.z;
    reached.facing = dot(spanned, spanned) > 0.0 ? normalize(spanned) : normals[0];
    reached.normal = dot(normal, normal) > 0.0 ? normalize(normal) : reached.facing;
    tangent = alongX * tangent.x + alongY * tangent.y + alongZ * tangent.z;
    tangent -= reached.normal * dot(reached.normal, tangent);
    reached.tangent = tangent;
    reached.handed = triangle.corners[0].handed * mirrored;
    reached.at = triangle.corners[0].at * weights.x
        + triangle.corners[1].at * weights.y
        + triangle.corners[2].at * weights.z;
    reached.bulgeOver = bulgeOf(reached.place, corners, normals, weights, 1.0);
    reached.bulgeUnder = bulgeOf(reached.place, corners, normals, weights, -1.0);
    reached.texelsAcross = sqrt(abs(over.x * under.y - over.y * under.x) / area);

    return reached;
}

public float4 sampled(uint texture, float2 at, Reach reach)
{
    Texture2D<float4> held = textures[NonUniformResourceIndex(texture)];

    if (reach.level < 0.0)
    {
        return held.SampleGrad(repeated, at, reach.over, reach.under);
    }

    float width;
    float height;

    held.GetDimensions(width, height);

    return held.SampleLevel(repeated, at, log2(max(reach.level * sqrt(width * height), 1e-6)));
}

float3 working(float3 colour, uint flags)
{
    if ((flags & IN_BT709) != 0)
    {
        return mul(WORKING_FROM_BT709, colour);
    }

    if ((flags & IN_DISPLAY_P3) != 0)
    {
        return mul(WORKING_FROM_DISPLAY_P3, colour);
    }

    return colour;
}

public float4 colourOf(Material material, float2 at, Reach reach)
{
    float4 colour = material.colour;

    if (material.colourTexture != NO_TEXTURE)
    {
        colour *= sampled(material.colourTexture, at, reach);
    }

    return colour;
}

public bool isCutAway(Material material, float2 at, Reach reach, float chance)
{
    if ((material.flags & (CUT_BELOW | CUT_BY_CHANCE)) == 0)
    {
        return false;
    }

    float alpha = colourOf(material, at, reach).a;

    return (material.flags & CUT_BELOW) != 0 ? alpha < material.cutBelow : alpha <= chance;
}

public float3 glowOf(Material material, float2 at, Reach reach)
{
    float3 glow = material.glow;

    if (any(glow > 0.0) && material.glowTexture != NO_TEXTURE)
    {
        glow *= sampled(material.glowTexture, at, reach).rgb;
    }

    return max(working(glow, material.flags), 0.0) * frame.exposure;
}

public Surface surfaceOf(Reached reached, Material material, Reach reach, float3 toward)
{
    float3 colour = colourOf(material, reached.at, reach).rgb;
    Surface surface;

    surface.place = reached.place;
    surface.facing = reached.facing;
    surface.normal = reached.normal;
    surface.glow = glowOf(material, reached.at, reach);
    surface.transmission = material.transmission;
    surface.solid = (material.flags & SOLID) != 0;
    surface.within = false;
    surface.absorbed = material.absorbed;

    if ((material.flags & SPECULAR_AND_GLOSS) != 0)
    {
        float4 specular = float4(material.surface, material.gloss);

        if (material.surfaceTexture != NO_TEXTURE)
        {
            specular *= sampled(material.surfaceTexture, reached.at, reach);
        }

        float strongest = max(specular.r, max(specular.g, specular.b));

        surface.diffuse = colour * (1.0 - strongest);
        surface.specular = specular.rgb;
        surface.roughness = 1.0 - specular.a;
    }
    else
    {
        float metalness = material.surface.x;
        float roughness = material.surface.y;

        if (material.surfaceTexture != NO_TEXTURE)
        {
            float4 held = sampled(material.surfaceTexture, reached.at, reach);
            float2 found = (material.flags & ROUGHNESS_IN_GREEN) != 0 ? held.gb : held.rg;

            roughness *= found.x;
            metalness *= found.y;
        }

        surface.diffuse = colour * (1.0 - metalness);
        surface.specular = lerp(float3(material.reflects), colour, metalness);
        surface.roughness = roughness;
    }

    surface.diffuse = saturate(working(surface.diffuse, material.flags));
    surface.specular = saturate(working(surface.specular, material.flags));
    surface.roughness = saturate(surface.roughness);

    if (material.reliefTexture != NO_TEXTURE && dot(reached.tangent, reached.tangent) > 0.0)
    {
        float2 slope = (sampled(material.reliefTexture, reached.at, reach).rg * 2.0 - 1.0) * material.relief;
        float3 tangent = normalize(reached.tangent);
        float3 other = cross(reached.normal, tangent) * reached.handed;
        float up = sqrt(max(1.0 - dot(slope, slope), 0.0));

        surface.normal = normalize(tangent * slope.x + other * slope.y + reached.normal * max(up, 1e-3));
    }

    if (dot(surface.facing, surface.normal) < 0.0)
    {
        surface.facing = -surface.facing;
    }

    float3 bulge = reached.bulgeOver;

    if (dot(surface.facing, toward) < 0.0)
    {
        surface.facing = -surface.facing;
        surface.normal = -surface.normal;
        surface.within = surface.solid;
        bulge = reached.bulgeUnder;
    }

    surface.bulge = max(dot(bulge, surface.facing), 0.0);

    float leaning = dot(surface.normal, toward);

    if (leaning < 1e-2)
    {
        surface.normal = normalize(surface.normal + toward * (1e-2 - leaning));
    }

    return surface;
}
