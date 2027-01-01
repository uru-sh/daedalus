// Cloudflare as the home asks it: its sign-in, its API and, for the program it
// brings, the maker's downloads. After the papers that the Rust tests go by
// (agent/src/controller/cloudflare/tests/pretend.rs). All it holds is in one
// file, which the test reads, and changes while nobody asks.
package main

import (
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"net/http"
	"net/url"
	"os"
	"strconv"
	"strings"
	"sync"
	"time"
)

const ACCOUNT = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

type thing = map[string]any

type holds struct {
	Zones, Records, Tunnels []thing
	// The codes that wait to be changed for a key, each with its challenge.
	Codes map[string]string
	// The keys that open the account now, and all that were ever given.
	Keys, Given []string
	// What was changed here, in order.
	Writes []string
	// "POST dns_records": that one is done and nobody hears of it, nor of
	// anything after it, until the test takes this away.
	Cut string
	Off bool
}

type account struct {
	sync.Mutex
	file string
}

func (a *account) read() (s holds) {
	text, err := os.ReadFile(a.file)
	if err == nil {
		err = json.Unmarshal(text, &s)
	}
	if err != nil {
		panic(err)
	}
	if s.Codes == nil {
		s.Codes = map[string]string{}
	}
	return s
}

// The power may go at any time, and a real one would still have it.
func (a *account) write(s holds) {
	text, _ := json.Marshal(s)
	f, err := os.Create(a.file + ".new")
	if err == nil {
		_, err = f.Write(text)
	}
	if err == nil {
		err = f.Sync()
	}
	if err == nil {
		err = os.Rename(f.Name(), a.file)
	}
	if err != nil {
		panic(err)
	}
	f.Close()
}

func random() string {
	b := make([]byte, 20)
	rand.Read(b)
	return hex.EncodeToString(b)
}

func number(q url.Values, key string, or int) int {
	if n, err := strconv.Atoi(q.Get(key)); err == nil {
		return n
	}
	return or
}

func tell(w http.ResponseWriter, code int, what any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(code)
	json.NewEncoder(w).Encode(what)
}

// The person says yes at once. What is wrong is said in place of a code.
func (a *account) signIn(w http.ResponseWriter, r *http.Request) {
	a.Lock()
	defer a.Unlock()
	s := a.read()
	q := r.URL.Query()
	r.ParseForm()
	switch r.Method + " " + r.URL.Path {
	case "GET /oauth2/auth":
		if q.Get("client_id") != "a-client" || q.Get("scope") != "some rights" ||
			q.Get("code_challenge_method") != "S256" || q.Get("redirect_uri") != "http://127.0.0.1:8976/callback" {
			http.Error(w, "not this client", http.StatusBadRequest)
			return
		}
		code := random()
		s.Codes[code] = q.Get("code_challenge")
		a.write(s)
		back := url.Values{"code": {code}, "state": {q.Get("state")}}
		http.Redirect(w, r, q.Get("redirect_uri")+"?"+back.Encode(), http.StatusFound)
	case "POST /oauth2/token":
		sum := sha256.Sum256([]byte(r.Form.Get("code_verifier")))
		wanted, there := s.Codes[r.Form.Get("code")]
		if !there || wanted != base64.RawURLEncoding.EncodeToString(sum[:]) {
			tell(w, http.StatusBadRequest, thing{"error": "invalid_grant"})
			return
		}
		delete(s.Codes, r.Form.Get("code"))
		key := random()
		s.Keys, s.Given = append(s.Keys, key), append(s.Given, key)
		a.write(s)
		tell(w, http.StatusOK, thing{"access_token": key, "token_type": "bearer", "expires_in": 3600})
	case "POST /oauth2/revoke":
		left := []string{}
		for _, key := range s.Keys {
			if key != r.Form.Get("token") {
				left = append(left, key)
			}
		}
		s.Keys = left
		a.write(s)
	default:
		http.NotFound(w, r)
	}
}

func no(code, number int, says string) (int, thing) {
	return code, thing{"success": false, "errors": []thing{{"code": number, "message": says}}, "messages": []string{}, "result": nil}
}

func good(result any) (int, thing) {
	return http.StatusOK, thing{"success": true, "errors": []thing{}, "messages": []string{}, "result": result}
}

func some(all []thing, q url.Values, most int) (int, thing) {
	page, per := number(q, "page", 1), number(q, "per_page", 20)
	if per > most {
		return no(http.StatusBadRequest, 1004, "per_page is too large")
	}
	from := min((page-1)*per, len(all))
	part := append([]thing{}, all[from:min(from+per, len(all))]...)
	code, said := good(part)
	said["result_info"] = thing{"count": len(part), "page": page, "per_page": per, "total_count": len(all)}
	return code, said
}

func where(all []thing, is func(thing) bool) (found []thing) {
	for _, one := range all {
		if is(one) {
			found = append(found, one)
		}
	}
	return found
}

func (s *holds) does(method string, path []string, q url.Values, body thing, up string) (int, thing) {
	switch {
	case len(path) == 1 && path[0] == "zones" && method == "GET":
		of := q.Get("account.id")
		return some(where(s.Zones, func(z thing) bool {
			return of == "" || z["account"].(thing)["id"] == of
		}), q, 50)
	case len(path) >= 3 && path[0] == "zones" && path[2] == "dns_records":
		return s.record(method, path[1], path[3:], q, body)
	case len(path) >= 3 && path[0] == "accounts" && path[1] == ACCOUNT && path[2] == "cfd_tunnel":
		return s.tunnel(method, path[3:], q, body, up)
	}
	return no(http.StatusNotFound, 7003, "No route for the URI")
}

func (s *holds) record(method, zone string, id []string, q url.Values, body thing) (int, thing) {
	its := where(s.Records, func(r thing) bool {
		return r["zone"] == zone && (len(id) == 0 || r["id"] == id[0])
	})
	switch {
	case method == "GET" && len(id) == 0:
		from := number(q, "cursor", 0)
		to := min(from+number(q, "per_page", 100), len(its))
		code, said := good(append([]thing{}, its[from:to]...))
		said["result_info"] = thing{}
		if q.Has("cursor") && to < len(its) {
			said["result_info"] = thing{"cursor": strconv.Itoa(to)}
		}
		return code, said
	case method == "POST" && len(id) == 0:
		if len(where(s.Records, func(r thing) bool { return r["name"] == body["name"] && r["type"] != "TXT" })) > 0 {
			return no(http.StatusBadRequest, 81053, "a record with that host already exists")
		}
		body["zone"], body["id"] = zone, random()[:32]
		s.Records = append(s.Records, body)
		return good(body)
	case len(its) != 1:
		return no(http.StatusNotFound, 81044, "record does not exist")
	case method == "GET":
		return good(its[0])
	case method == "DELETE":
		s.Records = where(s.Records, func(r thing) bool { return r["id"] != id[0] })
		return http.StatusOK, thing{"result": thing{"id": id[0]}}
	}
	return no(http.StatusMethodNotAllowed, 1000, "no such call")
}

func (s *holds) tunnel(method string, id []string, q url.Values, body thing, up string) (int, thing) {
	shown := func(t thing) thing {
		t["status"] = "inactive"
		if t["id"] == up {
			t["status"] = "healthy"
		}
		return t
	}
	for _, t := range s.Tunnels {
		shown(t)
	}
	switch {
	case method == "GET" && len(id) == 0:
		return some(where(s.Tunnels, func(t thing) bool {
			gone := t["deleted_at"] != nil
			return (!q.Has("is_deleted") || q.Get("is_deleted") == strconv.FormatBool(gone)) &&
				(!q.Has("uuid") || q.Get("uuid") == t["id"])
		}), q, 1000)
	case method == "POST" && len(id) == 0:
		if len(where(s.Tunnels, func(t thing) bool { return t["name"] == body["name"] && t["deleted_at"] == nil })) > 0 {
			return no(http.StatusConflict, 1013, "you already have a tunnel with this name")
		}
		r := random()
		t := shown(thing{"id": r[:8] + "-" + r[8:12] + "-4" + r[13:16] + "-8" + r[17:20] + "-" + r[20:32],
			"name": body["name"], "deleted_at": nil, "account_tag": ACCOUNT, "tun_type": "cfd_tunnel", "config_src": body["config_src"],
			"secret": base64.StdEncoding.EncodeToString([]byte(random()))})
		s.Tunnels = append(s.Tunnels, t)
		return good(t)
	}
	its := where(s.Tunnels, func(t thing) bool { return t["id"] == id[0] && t["deleted_at"] == nil })
	switch {
	case len(its) != 1:
		return no(http.StatusNotFound, 1003, "tunnel not found")
	case method == "GET" && len(id) == 2 && id[1] == "token":
		text, _ := json.Marshal(thing{"a": ACCOUNT, "t": id[0], "s": its[0]["secret"]})
		return good(base64.StdEncoding.EncodeToString(text))
	case method == "DELETE" && len(id) == 1:
		if its[0]["status"] == "healthy" {
			return no(http.StatusBadRequest, 1022, "the tunnel has active connections")
		}
		its[0]["deleted_at"] = time.Now().UTC().Format(time.RFC3339)
		return good(its[0])
	}
	return no(http.StatusMethodNotAllowed, 1000, "no such call")
}

// What no answer of the real one shows.
func bare(said any) any {
	switch v := said.(type) {
	case []thing:
		all := []any{}
		for _, one := range v {
			all = append(all, bare(one))
		}
		return all
	case thing:
		out := thing{}
		for key, value := range v {
			if key != "zone" && key != "secret" {
				out[key] = value
			}
		}
		return out
	}
	return said
}

func (a *account) api(w http.ResponseWriter, r *http.Request, up string) {
	a.Lock()
	defer a.Unlock()
	s := a.read()
	key, known := strings.TrimPrefix(r.Header.Get("Authorization"), "Bearer "), false
	for _, one := range s.Keys {
		known = known || one == key
	}
	if !known {
		code, said := no(http.StatusUnauthorized, 10000, "Authentication error")
		tell(w, code, said)
		return
	}
	if s.Off {
		w.WriteHeader(http.StatusBadGateway)
		return
	}
	body := thing{}
	json.NewDecoder(r.Body).Decode(&body)
	path := strings.Split(strings.TrimPrefix(r.URL.Path, "/client/v4/"), "/")
	code, said := s.does(r.Method, path, r.URL.Query(), body, up)
	if r.Method != "GET" {
		s.Writes = append(s.Writes, r.Method+" "+strings.Join(path, "/"))
	}
	if method, last, cuts := strings.Cut(s.Cut, " "); cuts && r.Method == method && path[len(path)-1] == last {
		s.Off, code = true, http.StatusBadGateway
	}
	a.write(s)
	said["result"] = bare(said["result"])
	tell(w, code, said)
}

// The tunnel that a name leads to.
func (a *account) leads(name string) string {
	a.Lock()
	defer a.Unlock()
	for _, r := range a.read().Records {
		if to, ours := strings.CutSuffix(r["content"].(string), ".cfargotunnel.com"); ours && r["name"] == name {
			return to
		}
	}
	return ""
}
