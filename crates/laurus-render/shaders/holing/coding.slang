implementing world;

#define CHOSEN_BY_NUMBER
#include "coded/met.slang"
#include "coded/answers.slang"
#include "coded/hollow.slang"

void hears(uint texture, Reach reach)
{
}

public static const bool CODES_CUT = true;

public struct ByCode
{
    public float3 place : PLACE;
    public nointerpolation uint first : FIRST_OF_ITS_RUN;

    public static ByCode at(float3 place, uint first)
    {
        return { place, first };
    }
};

public bool isCutByCode(Material material)
{
    return isCutBy(material);
}

public float alphaMetByCode(uint slot, uint triangle, float2 between)
{
    Instance instance = instances[slot];
    Material material = materials[instance.material];

    workedOutBy(material.ground, codedWhereMet(instance, material, triangle, between));

    return isThereByCode;
}

float2 betweenItsCorners(Triangle triangle, float3x4 transform, float3 place)
{
    float3 first = placed(transform, triangle.corners[0].position);
    float3 right = placed(transform, triangle.corners[1].position) - first;
    float3 down = placed(transform, triangle.corners[2].position) - first;
    float3 spanned = cross(right, down);
    float3 along = place - first;

    return float2(dot(cross(along, down), spanned), dot(cross(right, along), spanned))
        / max(dot(spanned, spanned), 1e-30);
}

public float alphaSeenByCode(uint slot, ByCode by, uint triangle)
{
    Instance instance = instances[slot];
    Material material = materials[instance.material];
    uint3 corners = cornersSeen(instance, by.first + triangle);
    Triangle seen = triangleAmong(instance, corners);
    float2 between = betweenItsCorners(seen, instance.worldFromGrid, by.place);
    Reached reached = reachedIn(instance, seen, between);
    Reach reach;

    reach.over = ddx(reached.at);
    reach.under = ddy(reached.at);
    reach.level = -1.0;

    Laying laying = Laying.among(instance, corners, between, reached.at, reach);

    laying.over = ddx(between);
    laying.under = ddy(between);
    workedOutBy(material.ground, codedAt(instance, reached, laying, material));

    return isThereByCode;
}

void worksOut(
    Instance instance,
    Reached reached,
    Laying laying,
    Material material,
    inout Looks looks,
    inout Surface surface)
{
}

void baresWhatWorkedOut(Material material, inout Bared bared)
{
}
