[noinline]
void laurusChosen(
#ifdef CHOSEN_BY_NUMBER
    uint number,
#endif
    uint4 rows,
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
    float3 place,
    float3 normal,
    float4 tangent,
    float seconds,
    uint thing,
    inout float3 colour,
    inout float3 finish,
    inout float3 leaned,
    inout float4 glow)
{
    float2 spot = at;
    float4 wide = reached;
    float far = level;
    uint word = laurusWord(rows, thing);
    uint found = laurusSet(word, beside, corners, between, spans, metres, spot, wide, far);

    colour = laurusReads(word, found, laurusHeld(spot), wide, far).rgb;
    finish = laurusCorner(cornersAt, word);
    glow = laurusTint(beside, corners, between);
    glow.x = laurusLets(laurusCutInTime(glow.y, laurusCut(glow.z, glow.w)), glow.x);
    glow.x = laurusSheens(colour, spot.x, glow.x);
    glow.x = laurusSeeps(finish, spot.y, spot.x, glow.x);
    glow.x = laurusCoats(spot.x, spot.y, finish, glow.x);
    glow.x = laurusGrains(spot.x, finish, glow.x);
}

Coded workedOutBy(uint number, Coded coded)
{
    float3 colour = coded.colour;
    float3 finish = coded.finish;
    float3 leaned = coded.leaned;
    float4 glow = coded.glow;

    asked = coded;
    laurusChosen(
#ifdef CHOSEN_BY_NUMBER
        number,
#endif
        coded.rows,
        coded.beside,
        coded.cornersAt,
        coded.corners,
        coded.between,
        coded.spans,
        coded.metres,
        coded.at,
        coded.reached,
        coded.level,
        coded.alongX,
        coded.alongY,
        coded.alongZ,
        coded.fromTheEye,
        coded.place,
        coded.normal,
        coded.tangent,
        coded.seconds,
        coded.thing,
        colour,
        finish,
        leaned,
        glow);

    coded.colour = colour;
    coded.finish = finish;
    coded.leaned = leaned;
    coded.glow = glow;

    return coded;
}
