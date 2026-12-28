package s7.claims;

import java.util.List;

/** What becomes of the login that was read. */
interface Reader {
    void read(Login login, List<String> steps) throws Exception;
}
