pub const HELPERS: &str = "struct Two
{
    float a;
    float b;
};

float looped(float x)
{
    for (int i = 0; i < 3; i++)
        x += 0.1;

    return x;
}

float takes(inout float x)
{
    x += 0.2;

    return x * 2.0;
}

float early(float x)
{
    if (x > 0.0)
        return 1.0;

    return x;
}

float late(float x)
{
    float held = x * 2.0;

    for (int i = 0; i < 2; i++)
        held += x;

    return held;
}

void split(float x, out float low, out float high)
{
    low = x * 0.5;
    high = x * 2.0;
}

float reads(Properties my)
{
    float held = my.share;

    for (int i = 0; i < 2; i++)
        held += 0.1;

    return held;
}

void dims(inout Surface surface)
{
    surface.colour *= 0.5;
}

";

pub const HALFWAY: &[&str] = &[
    "float a = at.x, b = a++ + 0.1;\n    surface.roughness = a;\n    surface.metal = b;",
    "float n = at.x;\n    surface.roughness = n++;\n    surface.metal = n;",
    "float n = at.x;\n    surface.roughness = ++n * 0.5;\n    surface.metal = n;",
    "float n = at.x;\n    n++;\n    --n;\n    n--;\n    surface.roughness = n;",
    "float n = at.x;\n    float m = (n = 0.7) + 0.1;\n    surface.roughness = n;\n    surface.metal = m;",
    "float n = at.x;\n    surface.roughness = (n += 0.5) * n;\n    surface.metal = n;",
    "float n = at.x;\n    surface.roughness = n + n++;\n    surface.metal = n;",
    "float n = at.x;\n    surface.roughness = at.y > 0.0 ? n++ : 0.2;\n    surface.metal = n;",
    "float n = at.x;\n    bool hit = at.y > 0.0 && (n += 1.0) > 0.5;\n    surface.roughness = n;\n    surface.metal = hit ? 1.0 : 0.0;",
    "float n = at.x;\n    if (n++ > 0.5)\n        surface.metal = n;\n    surface.roughness = n;",
    "float n = at.x;\n    float m = max(n++, n);\n    surface.roughness = n;\n    surface.metal = m;",
    "float n = at.x;\n    surface.colour = float3(n, n += 0.2, n);\n    surface.roughness = n;",
    "float a = at.x * 2.0, b = looped(a);\n    surface.roughness = a;\n    surface.metal = b;",
    "float a = at.x, b = takes(a);\n    surface.roughness = a;\n    surface.metal = b;",
    "float a = at.x, b = takes(a), c = a + b;\n    surface.roughness = c;\n    surface.metal = a;",
    "float a = at.x;\n    surface.metal = takes(a) + a;\n    surface.roughness = a;",
    "float a = 0.1;\n    if (at.x > 0.0)\n    {\n        a = 0.5;\n        surface.metal = a;\n    }\n    else\n    {\n        for (int i = 0; i < 3; i++)\n            a += 0.1;\n    }\n    surface.roughness = a;",
    "float a = 0.1;\n    if (at.x > 0.0)\n    {\n        for (int i = 0; i < 3; i++)\n            a += 0.1;\n    }\n    else\n    {\n        a = 0.5;\n        surface.metal = a;\n    }\n    surface.roughness = a;",
    "surface.roughness = at.x;\n    surface.metal = (surface.roughness = 0.9) * 0.5;",
    "surface.roughness = at.x;\n    surface.colour.xy = at;\n    surface.metal = surface.colour.y;",
    "surface.roughness = at.x;\n    surface.roughness *= fmod(at.y, 0.3);\n    surface.metal = surface.roughness;",
    "surface.roughness = late(at.x);\n    surface.metal = late(at.y) * 0.5;",
    "float a = at.x;\n    a *= 2.0;\n    for (int i = 0; i < 3; i++)\n        a += at.y;\n    a += 0.1;\n    surface.roughness = a;",
    "float a = at.x;\n    {\n        float a = at.y;\n        for (int i = 0; i < 2; i++)\n            a += 0.1;\n        surface.metal = a;\n    }\n    surface.roughness = a;",
    "float a = 0.3;\n    if (at.x > 0.0)\n    {\n        float a = at.y;\n        a += 1.0;\n        surface.metal = a;\n    }\n    surface.roughness = a;",
    "float a = 0.3;\n    {\n        a = at.x;\n        float a = 0.9;\n        a += at.y;\n        surface.metal = a;\n    }\n    surface.roughness = a;",
    "float a = 0.3;\n    if (at.x > 0.0)\n    {\n        a = 0.6;\n        float a = at.y;\n        surface.metal = takes(a);\n    }\n    surface.roughness = a;",
    "float a = at.x, b = at.y;\n    for (int i = 0; i < 3; i++)\n    {\n        a += b;\n        b *= 0.5;\n    }\n    surface.roughness = a;\n    surface.metal = b;",
    "float a = at.x;\n    for (int i = 0; i < 3; i++)\n    {\n        a += 0.1;\n        surface.metal += 0.1;\n    }\n    surface.roughness = a;",
    "for (int i = 0; i < 3; i++)\n    {\n        surface.metal += at.x;\n        surface.colour *= 0.9;\n    }\n    surface.roughness = surface.metal;",
    "my.share += at.x;\n    surface.roughness = my.share;",
    "my.share = 0.9;\n    surface.roughness = looped(my.share);",
    "float2 moved = at;\n    moved += 0.5;\n    moved.x = 0.2;\n    surface.roughness = moved.x + moved.y;",
    "float3 colour = float3(at, 0.2);\n    colour.xy = colour.yx;\n    colour.yz += at;\n    surface.colour = colour;",
    "float n = at.x;\n    while (n < 0.5)\n        n += 0.25;\n    surface.roughness = n;",
    "float n = at.x;\n    do\n    {\n        n += 0.25;\n    } while (n < 0.5);\n    surface.roughness = n;",
    "if (at.x > 0.0)\n    {\n        surface.metal = 1.0;\n        return surface;\n    }\n    surface.roughness = at.y;",
    "float a = at.x;\n    surface.roughness = early(a);\n    surface.metal = a;",
    "float low;\n    float high;\n    split(at.x, low, high);\n    surface.roughness = low;\n    surface.metal = high;",
    "float low = 0.1;\n    float high = 0.2;\n    if (at.y > 0.0)\n        split(at.x, low, high);\n    surface.roughness = low;\n    surface.metal = high;",
    "surface.colour = at.x;\n    dims(surface);\n    surface.roughness = surface.colour.x;",
    "Two two;\n    two.a = at.x;\n    two.b = at.y;\n    for (int i = 0; i < 3; i++)\n        two.a += two.b;\n    surface.roughness = two.a;\n    surface.metal = two.b;",
    "Two two;\n    two.a = at.x;\n    two.b = takes(two.a);\n    surface.roughness = two.a;\n    surface.metal = two.b;",
    "float a = at.x;\n    float b = a = at.y;\n    surface.roughness = a;\n    surface.metal = b;",
    "float a = at.x;\n    float b;\n    b = a = a * 2.0;\n    surface.roughness = a;\n    surface.metal = b;",
    "float a = at.x;\n    takes(a);\n    surface.roughness = a;",
    "float a = at.x;\n    surface.alpha = my.share;\n    surface.sheen = takes(a);\n    surface.sheenRoughness = a;",
    "my.share += at.x;\n    surface.roughness = reads(my);",
    "my.share += at.x;\n    surface.roughness = at.y;",
    "place.spot.at += 0.5;\n    surface.roughness = place.spot.at.x;",
    "float n = at.x;\n    while (n++ < 0.5)\n        surface.metal += 0.1;\n    surface.roughness = n;",
    "float n = at.x;\n    for (int i = 0; i < 3; n += float(i++))\n        surface.metal += 0.1;\n    surface.roughness = n;",
    "float a = 0.3;\n    {\n        a = 0.6;\n        float a = at.y;\n        for (int i = 0; i < 2; i++)\n            a += 0.1;\n        surface.metal = a;\n    }\n    surface.roughness = a;",
    "float a = at.x;\n    if (at.y > 0.0)\n    {\n        float held = a;\n        float a = held * 2.0;\n        for (int i = 0; i < 2; i++)\n            a += 0.1;\n        surface.metal = a;\n    }\n    surface.roughness = a;",
    "float a = at.x;\n    float held = a++;\n    return surface;",
];

pub const CANNOT_RUN: &[(&str, &str)] = &[
    (
        "float a = at.x;\n    float b = at.y;\n    a = b, b = 0.5;\n    surface.roughness = a;\n    surface.metal = b;",
        "a = b, b = 0.5;",
    ),
    (
        "float weights[2] = { at.x, at.y };\n    surface.roughness = weights[0];\n    surface.metal = weights[1];",
        "float weights[2] = { at.x, at.y };",
    ),
];

pub const LEFT_OUT: &[&str] = &[
    "if (false)\n        surface.metal = 1.0;",
    "bool is_off = false;\n    if (is_off)\n    {\n        surface.metal = 1.0;\n    }\n    else\n    {\n        surface.roughness = at.x;\n    }",
    "looped(at.x);\n    surface.roughness = at.y;",
    ";\n    {\n    }\n    float unread = at.x * 2.0;\n    surface.roughness = at.y;",
    "float unread = looped(at.x);\n    surface.roughness = late(at.y);",
];

pub fn surface_with_helpers(body: &str) -> String {
    format!(
        "import laurus;\n\n{HELPERS}struct Properties\n{{\n    [Number(0.3, 0.0, 1.0)]\n    float share;\n}};\n\n\
         Surface surfaceAt(Place place, Properties my)\n{{\n    float2 at = place.spot.at;\n    \
         Surface surface = Surface(place);\n\n    {body}\n\n    return surface;\n}}\n"
    )
}
