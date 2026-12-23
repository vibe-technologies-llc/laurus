module laurus;

static const float MOST_OF_A_PICTURE_A_PIXEL = 64.0;
static const float SIDES_PART_SHARPLY = 6.0;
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

    public float4 read(Picture picture)
    {
        return picture.at(x) * shares.x + picture.at(y) * shares.y + picture.at(z) * shares.z;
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

    public __init(Place place)
    {
        colour = 0.5;
        metal = 0.0;
        roughness = 0.6;
        reflectance = 0.04;
        occlusion = 1.0;
        normal = place.normal;
        glow = 0.0;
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
