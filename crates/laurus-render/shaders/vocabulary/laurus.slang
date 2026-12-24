module laurus;

static const float MOST_OF_A_PICTURE_A_PIXEL = 64.0;
static const float SIDES_PART_SHARPLY = 6.0;
static const float LEAST_STEP_IN_METRES = 0.0002;
static const uint NO_PICTURE = 0xffffffff;

[__AttributeUsage(_AttributeTargets.Var)]
public struct NumberAttribute
{
    public float usual;
    public float least;
    public float most;
};

[__AttributeUsage(_AttributeTargets.Var)]
public struct ColourAttribute
{
    public float red;
    public float green;
    public float blue;
};

[__AttributeUsage(_AttributeTargets.Var)]
public struct SwitchAttribute
{
    public int usual;
};

[__AttributeUsage(_AttributeTargets.Var)]
public struct PictureAttribute
{
    public string holds;
};

[__AttributeUsage(_AttributeTargets.Var)]
public struct HintAttribute
{
    public string says;
};

[__AttributeUsage(_AttributeTargets.Var)]
public struct SharedAttribute
{
    public string name;
};

public struct Spot
{
    public float2 at;
    public float2 over;
    public float2 under;
    public float level;

    public Spot scaled(float2 times)
    {
        Spot spot = this;

        spot.at *= times;
        spot.over *= times;
        spot.under *= times;
        spot.level *= sqrt(abs(times.x * times.y));

        return spot;
    }

    public Spot scaled(float times)
    {
        return scaled(float2(times));
    }

    public Spot moved(float2 by)
    {
        Spot spot = this;

        spot.at += by;

        return spot;
    }

    public Spot turned(float radians)
    {
        float2x2 turn = float2x2(cos(radians), -sin(radians), sin(radians), cos(radians));
        Spot spot = this;

        spot.at = mul(turn, at);
        spot.over = mul(turn, over);
        spot.under = mul(turn, under);

        return spot;
    }

    public float width()
    {
        return level < 0.0 ? max(length(over), length(under)) : level;
    }
};

public struct Picture
{
    internal uint texture;
    internal uint kind;

    public bool isGiven()
    {
        return texture != NO_PICTURE;
    }

    public float4 at(Spot spot)
    {
        return laurusReads(texture, kind, spot.at, float4(spot.over, spot.under), spot.level);
    }

    public float4 reliefAt(Spot spot)
    {
        return isGiven() ? at(spot) : float4(0.5, 0.5, 1.0, 1.0);
    }
};

public struct Place
{
    public Spot spot;
    public float3 world;
    public float3 fromTheEye;
    public float3 normal;
    public float3 tangent;
    public float3 bitangent;
    public float seconds;
    public uint thing;

    internal uint beside;
    internal uint cornersAt;
    internal uint3 corners;
    internal float2 between;
    internal float4 spans;
    internal float metres;
    internal float4 alongX;
    internal float4 alongY;
    internal float4 alongZ;

    public float4 tint()
    {
        return laurusTint(beside, corners, between);
    }

    public Spot set(uint number)
    {
        float4 reached = float4(spot.over, spot.under);
        Spot other = spot;

        laurusSet(number, beside, corners, between, spans, metres, other.at, reached, other.level);
        other.over = reached.xy;
        other.under = reached.zw;

        return other;
    }

    float3 axis(uint one)
    {
        return normalize(float3(alongX[one], alongY[one], alongZ[one]));
    }

    float3 within(float3 along)
    {
        return float3(dot(along, axis(0)), dot(along, axis(1)), dot(along, axis(2)));
    }

    public float3 own()
    {
        return within(fromTheEye - float3(alongX.w, alongY.w, alongZ.w));
    }

    public float3 ownNormal()
    {
        return within(normal);
    }

    public float3 alongTurned(float degrees)
    {
        float turned = radians(degrees);

        return tangent * cos(turned) + bitangent * sin(turned);
    }

    float3 standsAt(uint corner)
    {
        float4 stands = float4(laurusCorner(cornersAt, corner), 1.0);

        return float3(dot(alongX, stands), dot(alongY, stands), dot(alongZ, stands));
    }

    Spot flat(float3 stands, float3 rightward, float3 downward, uint side, float turnsAMetre)
    {
        Spot flat;

        flat.at = side == 0 ? stands.zy : side == 1 ? stands.xz : stands.xy;
        flat.over = side == 0 ? rightward.zy : side == 1 ? rightward.xz : rightward.xy;
        flat.under = side == 0 ? downward.zy : side == 1 ? downward.xz : downward.xy;
        flat.over = laurusHeld(flat.over * turnsAMetre);
        flat.under = laurusHeld(flat.under * turnsAMetre);
        flat.at *= turnsAMetre;
        flat.level = spot.level < 0.0 ? -1.0 : across() * turnsAMetre;

        return flat;
    }

    float across()
    {
        float3 first = standsAt(corners.x);
        float3 crossed = cross(standsAt(corners.y) - first, standsAt(corners.z) - first);

        return metres * sqrt(length(crossed));
    }

    public float3 varied()
    {
        return own() + float3(thing % 97) * 1.7;
    }

    public float chance()
    {
        return scattered(float3(thing % 8191, 7.0, 3.0));
    }

    float3x3 stepsAcross()
    {
        float3 first = standsAt(corners.x);
        float3 right = standsAt(corners.y) - first;
        float3 down = standsAt(corners.z) - first;

        if (spot.level < 0.0)
        {
            float3 rightward = right * spans.x + down * spans.y;
            float3 downward = right * spans.z + down * spans.w;
            float reach = max(length(rightward), length(downward));

            return float3x3(rightward, downward, float3(max(LEAST_STEP_IN_METRES / max(reach, 1e-9), 1.0)));
        }

        float reach = max(across(), LEAST_STEP_IN_METRES);
        float3 along = dot(tangent, tangent) > 0.0
            ? tangent
            : normalize(cross(normal, abs(normal.y) < 0.9 ? float3(0.0, 1.0, 0.0) : float3(1.0, 0.0, 0.0)));

        return float3x3(along * reach, cross(along, normal) * reach, float3(1.0));
    }

    public Place stepped(uint side)
    {
        float3x3 steps = stepsAcross();
        float times = steps[2].x;
        float3 by = steps[side & 1] * times;
        Place other = this;

        other.world += by;
        other.fromTheEye += by;

        if (spot.level < 0.0)
        {
            other.spot.at += ((side & 1) == 0 ? spot.over : spot.under) * times;
            other.between += ((side & 1) == 0 ? spans.xy : spans.zw) * times;

            return other;
        }

        float3 first = standsAt(corners.x);
        float3 right = standsAt(corners.y) - first;
        float3 down = standsAt(corners.z) - first;
        float shared = dot(right, down);
        float whole = max(dot(right, right) * dot(down, down) - shared * shared, 1e-30);
        float2 along = float2(dot(by, right), dot(by, down));

        other.between += float2(
            along.x * dot(down, down) - along.y * shared,
            along.y * dot(right, right) - along.x * shared) / whole;
        other.spot.at += ((side & 1) == 0 ? float2(1.0, 0.0) : float2(0.0, 1.0))
            * spot.level * length(by) / max(across(), 1e-9);

        return other;
    }

    public float3 raisedBy(float here, float right, float down, float metres)
    {
        float3x3 steps = stepsAcross();
        float3 rightward = steps[0] * steps[2].x;
        float3 downward = steps[1] * steps[2].x;
        float3 across = cross(downward, normal);
        float3 along = cross(normal, rightward);
        float spread = dot(rightward, across);
        float3 slope = (across * (right - here) + along * (down - here)) * metres * sign(spread);
        float3 leans = normal * abs(spread) - slope;

        return dot(leans, leans) > 0.0 ? normalize(leans) : normal;
    }

    public float2 facedBy(float3 leaned, float sharpness)
    {
        float faces = saturate(abs(dot(leaned, normalize(fromTheEye))));

        return float2(faces, pow(1.0 - faces, max(sharpness, 0.0)));
    }

    public Sides ofTheWorld(float turnsAMetre)
    {
        return sides(false, turnsAMetre);
    }

    public Sides ofItsOwn(float turnsAMetre)
    {
        return sides(true, turnsAMetre);
    }

    Sides sides(bool isOfItsOwn, float turnsAMetre)
    {
        float3 first = standsAt(corners.x);
        float3 right = standsAt(corners.y) - first;
        float3 down = standsAt(corners.z) - first;
        float3 rightward = right * spans.x + down * spans.y;
        float3 downward = right * spans.z + down * spans.w;
        float3 stands = isOfItsOwn ? own() : world;
        float3 faces = isOfItsOwn ? ownNormal() : normal;
        Sides sides;

        if (isOfItsOwn)
        {
            rightward = within(rightward);
            downward = within(downward);
        }

        sides.x = flat(stands, rightward, downward, 0, turnsAMetre);
        sides.y = flat(stands, rightward, downward, 1, turnsAMetre);
        sides.z = flat(stands, rightward, downward, 2, turnsAMetre);
        sides.shares = pow(abs(faces), SIDES_PART_SHARPLY);
        sides.shares /= sides.shares.x + sides.shares.y + sides.shares.z;
        sides.isOfItsOwn = isOfItsOwn;

        return sides;
    }

    public float metresAcross()
    {
        if (spot.level >= 0.0)
        {
            return across();
        }

        float3 first = standsAt(corners.x);
        float3 right = standsAt(corners.y) - first;
        float3 down = standsAt(corners.z) - first;

        return max(length(right * spans.x + down * spans.y), length(right * spans.z + down * spans.w));
    }

    public float3 leaned(float4 relief, float strength)
    {
        if (dot(tangent, tangent) <= 0.0)
        {
            return normal;
        }

        float2 slope = (relief.rg * 2.0 - 1.0) * strength;
        float3 leans = float3(slope, max(sqrt(max(1.0 - dot(slope, slope), 0.0)), 1e-3));

        return normalize(tangent * leans.x + bitangent * leans.y + normal * leans.z);
    }

    public float3 leantAgainst(float3 ownSlope)
    {
        float3 slope = axis(0) * ownSlope.x + axis(1) * ownSlope.y + axis(2) * ownSlope.z;

        return normalize(normal - slope + normal * dot(slope, normal));
    }
};

public struct Sides
{
    public Spot x;
    public Spot y;
    public Spot z;
    public float3 shares;

    internal bool isOfItsOwn;

    public float4 read(Picture picture)
    {
        return picture.at(x) * shares.x + picture.at(y) * shares.y + picture.at(z) * shares.z;
    }

    public float3 leaned(Place place, Picture relief, float strength)
    {
        float2 onX = (relief.reliefAt(x).rg * 2.0 - 1.0) * float2(1.0, -1.0) * shares.x;
        float2 onY = (relief.reliefAt(y).rg * 2.0 - 1.0) * float2(1.0, -1.0) * shares.y;
        float2 onZ = (relief.reliefAt(z).rg * 2.0 - 1.0) * float2(1.0, -1.0) * shares.z;
        float3 leans = float3(onY.x + onZ.x, onX.y + onZ.y, onX.x + onY.y) * strength;

        if (isOfItsOwn)
        {
            return place.leantAgainst(-leans);
        }

        return normalize(place.normal + leans - place.normal * dot(leans, place.normal));
    }
};

public struct Surface
{
    public float3 colour;
    public float metal;
    public float roughness;
    public float reflectance;
    public float occlusion;
    public float3 normal;
    public float3 glow;
    public float alpha;
    public float letsThrough;
    public float3 sheen;
    public float sheenRoughness;
    public float seeps;
    public float3 seepsMillimetres;
    public float seepsForward;
    public float coat;
    public float coatRoughness;
    public float3 coatNormal;
    public float grain;
    public float3 grainAlong;

    public __init(Place place)
    {
        colour = 0.5;
        metal = 0.0;
        roughness = 0.6;
        reflectance = 0.04;
        occlusion = 1.0;
        normal = place.normal;
        glow = 0.0;
        alpha = 1.0;
        letsThrough = 0.0;
        sheen = 0.0;
        sheenRoughness = 0.5;
        seeps = 0.0;
        seepsMillimetres = 10.0;
        seepsForward = 0.0;
        coat = 0.0;
        coatRoughness = 0.05;
        coatNormal = place.normal;
        grain = 0.0;
        grainAlong = place.tangent;
    }
};

public float scattered(float3 cell)
{
    uint3 at = uint3(int3(floor(cell)));
    uint mixed = at.x * 0x9e3779b1u + at.y * 0x85ebca77u + at.z * 0xc2b2ae3du;

    mixed = (mixed ^ (mixed >> 15)) * 0x2c1b3c6du;
    mixed = (mixed ^ (mixed >> 12)) * 0x297a2d39u;
    mixed ^= mixed >> 15;

    return float(mixed & 0xffffff) / 16777215.0;
}

public float noise(float3 at)
{
    float3 first = floor(at);
    float3 within = at - first;
    float3 eased = within * within * (3.0 - 2.0 * within);
    float4 near = float4(
        scattered(first),
        scattered(first + float3(1.0, 0.0, 0.0)),
        scattered(first + float3(0.0, 1.0, 0.0)),
        scattered(first + float3(1.0, 1.0, 0.0)));
    float4 far = float4(
        scattered(first + float3(0.0, 0.0, 1.0)),
        scattered(first + float3(1.0, 0.0, 1.0)),
        scattered(first + float3(0.0, 1.0, 1.0)),
        scattered(first + float3(1.0, 1.0, 1.0)));
    float4 through = lerp(near, far, eased.z);
    float2 down = lerp(through.xy, through.zw, eased.y);

    return lerp(down.x, down.y, eased.x);
}

public float rough(float3 at, uint octaves)
{
    float found = 0.0;
    float share = 0.5;
    float all = 0.0;

    for (uint one = 0; one < min(octaves, 8); one++)
    {
        found += noise(at) * share;
        all += share;
        at = at * 2.03 + 17.17;
        share *= 0.5;
    }

    return all > 0.0 ? found / all : 0.0;
}

public float grained(float3 at, uint octaves, float width)
{
    float found = 0.0;
    float share = 0.5;
    float all = 0.0;

    for (uint one = 0; one < min(octaves, 8); one++)
    {
        found += lerp(noise(at), 0.5, smoothstep(0.35, 1.0, width)) * share;
        all += share;
        at = at * 2.03 + 17.17;
        width *= 2.03;
        share *= 0.5;
    }

    return all > 0.0 ? found / all : 0.0;
}

public float3 celled(float3 at)
{
    float3 cell = floor(at);
    float3 own = cell;
    float nearest = 8.0;
    float next = 8.0;

    for (int z = -1; z <= 1; z++)
    {
        for (int y = -1; y <= 1; y++)
        {
            for (int x = -1; x <= 1; x++)
            {
                float3 other = cell + float3(x, y, z);
                float3 stands = other + float3(
                    scattered(other),
                    scattered(other + 41.0),
                    scattered(other + 83.0));
                float far = length(stands - at);

                next = min(next, max(far, nearest));

                if (far < nearest)
                {
                    nearest = far;
                    own = other;
                }
            }
        }
    }

    return float3(nearest, next - nearest, scattered(own + 127.0));
}

public float divided(float one, float other)
{
    return other == 0.0 ? 0.0 : one / other;
}

public float2 divided(float2 one, float2 other)
{
    return float2(divided(one.x, other.x), divided(one.y, other.y));
}

public float3 divided(float3 one, float3 other)
{
    return float3(divided(one.x, other.x), divided(one.y, other.y), divided(one.z, other.z));
}

public float remainder(float one, float other)
{
    return one - other * floor(divided(one, other));
}

public float2 remainder(float2 one, float2 other)
{
    return one - other * floor(divided(one, other));
}

public float3 remainder(float3 one, float3 other)
{
    return one - other * floor(divided(one, other));
}

public float powered(float one, float by)
{
    return one > 0.0 ? pow(one, by) : 0.0;
}

public float2 powered(float2 one, float2 by)
{
    return float2(powered(one.x, by.x), powered(one.y, by.y));
}

public float3 powered(float3 one, float3 by)
{
    return float3(powered(one.x, by.x), powered(one.y, by.y), powered(one.z, by.z));
}

public float remapped(float value, float2 from, float2 to, bool isHeld)
{
    float share = divided(value - from.x, from.y - from.x);

    return lerp(to.x, to.y, isHeld ? saturate(share) : share);
}

public float3 ramped<let COUNT : int>(float at, bool isEased, float4 stops[COUNT])
{
    float3 found = stops[0].yzw;

    [ForceUnroll]
    for (int one = 1; one < COUNT; one++)
    {
        float share = saturate(divided(at - stops[one - 1].x, stops[one].x - stops[one - 1].x));

        share = stops[one].x > stops[one - 1].x ? share : float(at >= stops[one].x);
        found = lerp(found, stops[one].yzw, isEased ? share * share * (3.0 - 2.0 * share) : share);
    }

    return found;
}

public Surface surfaced(
    float3 colour,
    float metal,
    float roughness,
    float reflectance,
    float occlusion,
    float3 normal,
    float3 glow)
{
    Surface surface;

    surface.colour = colour;
    surface.metal = metal;
    surface.roughness = roughness;
    surface.reflectance = reflectance;
    surface.occlusion = occlusion;
    surface.normal = normal;
    surface.glow = glow;
    surface.alpha = 1.0;
    surface.letsThrough = 0.0;
    surface.sheen = 0.0;
    surface.sheenRoughness = 0.5;
    surface.seeps = 0.0;
    surface.seepsMillimetres = 10.0;
    surface.seepsForward = 0.0;
    surface.coat = 0.0;
    surface.coatRoughness = 0.05;
    surface.coatNormal = 0.0;
    surface.grain = 0.0;
    surface.grainAlong = 0.0;

    return surface;
}

public Surface layered(Surface under, Surface over, float share)
{
    float part = saturate(share);
    Surface surface = surfaced(
        lerp(under.colour, over.colour, part),
        lerp(under.metal, over.metal, part),
        lerp(under.roughness, over.roughness, part),
        lerp(under.reflectance, over.reflectance, part),
        lerp(under.occlusion, over.occlusion, part),
        normalize(lerp(under.normal, over.normal, part)),
        lerp(under.glow, over.glow, part));

    surface.alpha = lerp(under.alpha, over.alpha, part);
    surface.letsThrough = lerp(under.letsThrough, over.letsThrough, part);
    surface.sheen = lerp(under.sheen, over.sheen, part);
    surface.sheenRoughness = lerp(under.sheenRoughness, over.sheenRoughness, part);
    surface.seeps = lerp(under.seeps, over.seeps, part);
    surface.seepsMillimetres = lerp(under.seepsMillimetres, over.seepsMillimetres, part);
    surface.seepsForward = lerp(under.seepsForward, over.seepsForward, part);
    surface.coat = lerp(under.coat, over.coat, part);
    surface.coatRoughness = lerp(under.coatRoughness, over.coatRoughness, part);
    surface.coatNormal = lerp(under.coatNormal, over.coatNormal, part);
    surface.grain = lerp(under.grain, over.grain, part);
    surface.grainAlong = lerp(under.grainAlong, over.grainAlong, part);

    return surface;
}

[noinline]
internal uint laurusWord(uint4 rows, uint word)
{
    return rows[word & 3] + word;
}

[noinline]
internal float4 laurusReads(uint texture, uint kind, float2 at, float4 reached, float level)
{
    return float4(at, float(texture), float(kind)) + reached * level;
}

[noinline]
internal float4 laurusTint(uint beside, uint3 corners, float2 between)
{
    return float4(float3(corners), float(beside)) * between.x;
}

[noinline]
internal uint laurusSet(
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
    at += between * float(set + beside);
    reached += spans;
    level += metres;

    return corners.x;
}

[noinline]
internal float2 laurusHeld(float2 stretched)
{
    return clamp(stretched, -MOST_OF_A_PICTURE_A_PIXEL, MOST_OF_A_PICTURE_A_PIXEL);
}

[noinline]
internal float3 laurusCorner(uint cornersAt, uint corner)
{
    return float3(float(cornersAt), float(corner), 0.0);
}

[noinline]
public float laurusCut(float alpha, float metal)
{
    return alpha + metal;
}

[noinline]
public float laurusCutInTime(float alpha, float metal)
{
    return alpha - metal;
}

[noinline]
public float laurusLets(float share, float metal)
{
    return share * metal;
}

[noinline]
public float laurusSheens(float3 colour, float roughness, float metal)
{
    return dot(colour, float3(roughness)) * metal;
}

[noinline]
public float laurusSeeps(float3 metres, float share, float forward, float metal)
{
    return dot(metres, float3(share, forward, metal));
}

[noinline]
public float laurusCoats(float strength, float roughness, float3 normal, float metal)
{
    return dot(normal, float3(strength, roughness, metal));
}

[noinline]
public float laurusGrains(float strength, float3 along, float metal)
{
    return dot(along, float3(strength)) * metal;
}

public struct WordsOf<let COUNT : uint>
{
    internal uint each[COUNT];
};

public T propertiesOf<T>(uint4 rows)
{
    WordsOf<sizeof(T) / 4> words;

    [ForceUnroll]
    for (uint one = 0; one < sizeof(T) / 4; one++)
    {
        words.each[one] = laurusWord(rows, one);
    }

    return reinterpret<T>(words);
}

public Place placeOf(
    uint beside,
    uint cornersAt,
    uint3 corners,
    float2 between,
    float4 spans,
    float metres,
    float2 at,
    float4 reached,
    float level,
    float4 alongX,
    float4 alongY,
    float4 alongZ,
    float3 fromTheEye,
    float3 world,
    float3 normal,
    float4 tangent,
    float seconds,
    uint thing)
{
    Place place;

    place.spot.at = at;
    place.spot.over = reached.xy;
    place.spot.under = reached.zw;
    place.spot.level = level;
    place.world = world;
    place.fromTheEye = fromTheEye;
    place.normal = normal;
    place.tangent = dot(tangent.xyz, tangent.xyz) > 0.0 ? normalize(tangent.xyz) : float3(0.0);
    place.bitangent = cross(normal, place.tangent) * tangent.w;
    place.seconds = seconds;
    place.thing = thing;
    place.beside = beside;
    place.cornersAt = cornersAt;
    place.corners = corners;
    place.between = between;
    place.spans = spans;
    place.metres = metres;
    place.alongX = alongX;
    place.alongY = alongY;
    place.alongZ = alongZ;

    return place;
}
