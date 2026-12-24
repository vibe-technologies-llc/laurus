implementing world;

#include "met.slang"

static const float AS_GOOD_AS_ONE = 1e-4;
static const float NOTHING_IS = -1e38;
static const uint ANSWERS_OF_A_CODE = 2;
static const uint WHETHER_IT_IS_THERE = 1;
[vk::constant_id(3)] const bool SOME_ARE_CUT = false;
static float reflectedByACode = NOT_WORKED_OUT;

public static const bool CODES_CUT = true;

public struct ByCode
{
    public static ByCode at(float3 place, uint first)
    {
        return {};
    }
};

public struct Holed
{
    public uint slot;
    public uint triangle;
    public float2 between;
    public float alpha;
};

public bool isCutByCode(Material material)
{
    return SOME_ARE_CUT && isCutBy(material);
}

public float alphaMetByCode(uint slot, uint triangle, float2 between)
{
    Holed holed;

    holed.slot = slot;
    holed.triangle = triangle;
    holed.between = between;
    holed.alpha = WHOLLY_THERE;
    CallShader(materials[instances[slot].material].ground * ANSWERS_OF_A_CODE + WHETHER_IT_IS_THERE, holed);

    return holed.alpha;
}

public float alphaSeenByCode(uint slot, ByCode by, uint triangle)
{
    return WHOLLY_THERE;
}

void worksOut(
    Instance instance,
    Reached reached,
    Laying laying,
    Material material,
    inout Looks looks,
    inout Surface surface)
{
    if ((material.flags & CODED) == 0)
    {
        return;
    }

    Coded coded = codedAt(instance, reached, laying, material);

    reflectedByACode = NOT_WORKED_OUT;
    CallShader(material.ground * ANSWERS_OF_A_CODE, coded);

    if (coded.glow.w < NOTHING_IS)
    {
        return;
    }

    float3 colour = coded.colour;
    float3 leaned = coded.leaned;
    float4 glow = coded.glow;
    float metalness = saturate(coded.finish.x);
    float open = saturate(coded.finish.z);
    float bent = dot(leaned, leaned);

    looks.diffuse = saturate(working(colour * (1.0 - metalness), IN_BT709)) * open;
    looks.specular = saturate(working(lerp(float3(glow.w), colour, metalness), IN_BT709)) * open;
    looks.roughness = saturate(coded.finish.y);
    looks.metalness = metalness;
    reflectedByACode = saturate(glow.w);
    surface.letsThrough = coded.metres > 0.0 ? min(coded.metres, 1.0) : 0.0;
    surface.sheen = anyHasASheen() ? coded.thing : 0;
    surface.seeps = anySeeps() && any(coded.rows.xy != 0)
        ? Seeping.givingBack(coded.rows.xy, looks.diffuse)
        : uint2(0);
    surface.glow = max(working(glow.rgb, IN_BT709), 0.0) * frame.exposure;

    if (!all(isfinite(surface.glow)))
    {
        surface.glow = 0.0;
    }

    if (!isfinite(bent) || bent < 1e-12)
    {
        surface.normal = reached.normal;
    }
    else
    {
        surface.normal = abs(bent - 1.0) < AS_GOOD_AS_ONE ? leaned : leaned / sqrt(bent);
    }
}

void baresWhatWorkedOut(Material material, inout Bared bared)
{
    if ((material.flags & CODED) != 0 && reflectedByACode > NOTHING_IS)
    {
        bared.reflects = reflectedByACode;
    }
}
