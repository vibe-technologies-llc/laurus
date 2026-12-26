fn touches(other) {
    if other.person == () {
        return;
    }

    tell(find("score"), "coin");
    remove(me);
}
