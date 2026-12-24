module wearing;

import shared.laidover;
import shared.shape;
import shared.viewed;
import shared.world;

static const float LEAST_LEFT_BARE = 1.0 / 512.0;
static const float REFLECTED_BY_PAINT = 0.04;

public struct Footprint
{
    public float3 over;
    public float3 under;
    public float metresAcross;

    public static Footprint ofAPixel(float3 over, float3 under)
    {
        Footprint footprint;

        footprint.over = over;
        footprint.under = under;
        footprint.metresAcross = -1.0;

        return footprint;
    }

    public static Footprint ofARay(float metresAcross)
    {
        Footprint footprint;

        footprint.over = 0.0;
        footprint.under = 0.0;
        footprint.metresAcross = metresAcross;

        return footprint;
    }

    public bool isOfARay()
    {
        return metresAcross >= 0.0;
    }
};

struct Coat
{
    float3 colour;
    float3 leans;
    float2 finish;
    float4 bare;

    static Coat none()
    {
        Coat coat;

        coat.colour = 0.0;
        coat.leans = 0.0;
        coat.finish = 0.0;
        coat.bare = 1.0;

        return coat;
    }

    bool isThere()
    {
        return any(bare < 1.0);
    }

    bool hidesAll()
    {
        return all(bare < LEAST_LEFT_BARE);
    }
};

Read readOn(Decal decal, float3 within, Footprint footprint)
{
    float3 rightward = decal.rightward() * 0.5;
    float3 downward = decal.upward() * -0.5;
    Read read;

    read.at = float2(within.x, -within.y) * 0.5 + 0.5;
    read.reach.over = heldToATexture(
        float2(dot(rightward, footprint.over), dot(downward, footprint.over)));
    read.reach.under = heldToATexture(
        float2(dot(rightward, footprint.under), dot(downward, footprint.under)));
    read.reach.level = footprint.isOfARay()
        ? footprint.metresAcross * sqrt(length(rightward) * length(downward))
        : -1.0;

    return read;
}

float wideEnoughToBeSeen(Decal decal, float3 place, Footprint footprint)
{
    if (footprint.isOfARay())
    {
        return 1.0;
    }

    float across = 2.0 / max(length(decal.rightward()), length(decal.upward()));

    return saturate(across / metresOfAShownPixel(length(place)) - 1.0);
}

struct Pictured
{
    float4 colour;
    float2 finish;
    float3 leaned;
    bool isRaised;
};

Pictured picturedBy(Material material, Read read)
{
    Pictured pictured;

    pictured.colour = colourOf(material, read.at, read.reach);
    pictured.finish = 1.0;
    pictured.leaned = float3(0.0, 0.0, 1.0);
    pictured.isRaised = material.reliefTexture != NO_TEXTURE;

    if (material.surfaceTexture != NO_TEXTURE)
    {
        pictured.finish = finishIn(material, sampled(material.surfaceTexture, read));
    }

    if (pictured.isRaised)
    {
        pictured.leaned = leanedBy(material, read);
    }

    return pictured;
}

float3 leansBy(Decal decal, float3 leaned, float3 normal)
{
    float3 right = decal.rightward();
    float3 tangent = right - normal * dot(normal, right);

    tangent /= max(length(tangent), 1e-20);

    return tangent * leaned.x + cross(normal, tangent) * leaned.y + normal * (leaned.z - 1.0);
}

Coat coatOver(uint instance, Surface surface, uint smooth, Footprint footprint)
{
    float3 place = amongTheDecals(surface.place);
    Uppermost uppermost = uppermostOver(
        place,
        instances[instance].stillness,
        instances[instance].thing);
    Coat coat = Coat.none();

    for (uint found = 0; found < MOST_OVER_A_PLACE && !coat.hidesAll(); found++)
    {
        uint above = uppermost.at(found);

        if (above == 0)
        {
            break;
        }

        Decal decal = decals[above - 1];
        float3 within = decal.within(place);
        float seen = decal.faded(within.z, unfolded(unpackSnorm2x16ToFloat(smooth)))
            * wideEnoughToBeSeen(decal, surface.place, footprint);

        if (seen <= 0.0)
        {
            continue;
        }

        Material material = materials[decal.material];
        Pictured pictured = picturedBy(material, readOn(decal, within, footprint));
        float4 colour = decal.colour * pictured.colour;
        float2 finish = float2(decal.roughness, decal.metalness) * pictured.finish;
        float4 covers = decal.strengths * (seen * saturate(colour.a));

        covers.y = pictured.isRaised ? covers.y : 0.0;

        coat.colour += saturate(working(colour.rgb, material.flags)) * (coat.bare.x * covers.x);
        coat.leans += leansBy(decal, pictured.leaned, surface.normal) * (coat.bare.y * covers.y);
        coat.finish += saturate(finish) * coat.bare.zw * covers.zw;
        coat.bare *= 1.0 - covers;
    }

    return coat;
}

void isPolishedUnder(inout Surface surface, Coat coat)
{
    if (!surface.isPolished())
    {
        return;
    }

    Polish polish = surface.itsPolish();

    polish.coat *= coat.bare.z;
    polish.coatNormal = normalize(polish.coatNormal + coat.leans);
    polish.grain *= coat.bare.z;
    surface.isPolishedAs(polish);
}

void wears(inout Surface surface, Coat coat, Bared bared)
{
    float metalness = bared.metalness;
    bool isMostlyMetal = metalness > 0.5;
    float3 colour = isMostlyMetal
        ? (surface.specular - bared.reflects * (1.0 - metalness)) / metalness
        : surface.diffuse / (1.0 - metalness);
    float3 reflected = isMostlyMetal
        ? float3(bared.reflects)
        : (surface.specular - colour * metalness) / (1.0 - metalness);

    colour = coat.colour + colour * coat.bare.x;
    reflected = lerp(float3(REFLECTED_BY_PAINT), reflected, coat.bare.x);
    metalness = coat.finish.y + metalness * coat.bare.w;

    surface.diffuse = saturate(colour * (1.0 - metalness));
    surface.specular = saturate(lerp(reflected, colour, metalness));
    surface.roughness = saturate(coat.finish.x + surface.roughness * coat.bare.z);
    isPolishedUnder(surface, coat);
    surface.normal = normalize(surface.normal + coat.leans);
    surface.showsOfItsSheen(coat.bare.x);
    surface.showsOfWhatSeeps(coat.bare.x, 1.0);
}

public void wearsItsDecals(
    inout Surface surface,
    Bared bared,
    uint instance,
    Footprint footprint,
    float3 toward)
{
    if (frame.twigsOfTheDecals == 0 || surface.transmission > 0.0 || surface.waved)
    {
        return;
    }

    Coat coat = coatOver(instance, surface, bared.smooth, footprint);

    if (coat.isThere())
    {
        wears(surface, coat, bared);
        surface.normal = leaningToward(surface.normal, toward);
    }
}
