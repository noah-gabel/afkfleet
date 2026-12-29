package s7.claims;

/** What becomes of the login that was read. */
interface Reader {
    void read(Login login, Way way) throws Exception;
}
