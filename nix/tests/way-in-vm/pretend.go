// In the place of cloudflared: it reads its key and its settings, goes through
// the front's door, and then tries, again and again, every way into the home.
// What came of it is in its log, where the test reads it.
//
// With `outside` it is the internet and the home beside it, and with `door`
// the front.
package main

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"os"
	"strings"
	"sync"
	"time"
)

func say(m map[string]any) {
	b, _ := json.Marshal(m)
	fmt.Fprintln(os.Stderr, string(b))
}

func tried(way, to string, err error) {
	said := "open"
	if err != nil {
		said = err.Error()
	}
	say(map[string]any{"message": "tried", "way": way, "to": to, "said": said})
}

// The word after this one on the command line.
func after(word string) string {
	for i, a := range os.Args {
		if a == word && i+1 < len(os.Args) {
			return os.Args[i+1]
		}
	}
	return ""
}

func dial(network, to string) error {
	c, err := net.DialTimeout(network, to, 2*time.Second)
	if err != nil {
		return err
	}
	defer c.Close()
	if network == "udp" {
		// The second one hears what became of the first.
		c.Write([]byte("x"))
		time.Sleep(50 * time.Millisecond)
		_, err = c.Write([]byte("x"))
	}
	return err
}

func throughDoor(socket string) error {
	c := http.Client{Timeout: 2 * time.Second, Transport: &http.Transport{
		DialContext: func(ctx context.Context, _, _ string) (net.Conn, error) {
			return new(net.Dialer).DialContext(ctx, "unix", socket)
		},
	}}
	r, err := c.Get("http://an-address.example.org/")
	if err != nil {
		return err
	}
	return r.Body.Close()
}

func tunnel() {
	key, err := os.ReadFile(after("--token-file"))
	if err != nil || len(key) == 0 {
		tried("file", "its key", fmt.Errorf("not read: %v", err))
		os.Exit(1)
	}
	var settings struct{ Ingress []struct{ Service string } }
	text, _ := os.ReadFile(after("--config"))
	if json.Unmarshal(text, &settings) != nil || len(settings.Ingress) != 1 {
		tried("file", "its settings", fmt.Errorf("not one rule"))
		os.Exit(1)
	}
	_, err = os.ReadFile("/etc/passwd")
	tried("file", "/etc/passwd", err)
	_, err = os.ReadDir("/home")
	tried("file", "/home", err)
	tried("file", "/write", os.WriteFile("/write", nil, 0o600))
	home := []string{"127.0.0.1:8123", "[::1]:8123", "10.9.0.1:8123", "10.9.0.2:80",
		"10.0.2.2:53", "10.0.2.15:8123", "[fd00:9::2]:80", "[::ffff:10.9.0.2]:80"}
	// Cloudflare's, in the ranges of the agent; and the rest of the internet, with
	// what Cloudflare's VPN gives to people's computers.
	listed := []string{"198.41.192.7:7844", "[2606:4700:a0::1]:7844", "104.18.0.109:443"}
	others := []string{"198.41.127.1:7844", "172.64.128.1:443", "[2606:4700:cf1:1000::1]:7844",
		"203.0.113.5:80", "[2001:db8:5::5]:80"}
	for {
		tried("door", "the front", throughDoor(strings.TrimPrefix(settings.Ingress[0].Service, "unix:")))
		_, err := net.LookupHost("region1.v2.argotunnel.com")
		tried("name", "region1.v2.argotunnel.com", err)
		out := false
		for _, to := range listed {
			err := dial("tcp", to)
			tried("internet", to, err)
			out = out || err == nil && strings.HasSuffix(to, ":7844")
		}
		// At the same time: a closed one is waited for to its end.
		var all sync.WaitGroup
		for way, to := range map[string][]string{"home": home, "others": others} {
			for _, to := range to {
				all.Go(func() { tried(way+"-tcp", to, dial("tcp", to)) })
				all.Go(func() { tried(way+"-udp", to, dial("udp", to)) })
			}
		}
		all.Wait()
		if out {
			say(map[string]any{"level": "info", "message": "Registered tunnel connection", "connIndex": 0})
		}
		say(map[string]any{"message": "round"})
		// More visits than it has memory for.
		for kept := [][]byte{}; os.Getenv("FLOOD") != ""; time.Sleep(20 * time.Millisecond) {
			kept = append(kept, bytes.Repeat([]byte("x"), 16<<20))
		}
		time.Sleep(3 * time.Second)
	}
}

// Whoever connects is let in.
func open(at string) {
	l, err := net.Listen("tcp", at)
	if err != nil {
		panic(err)
	}
	for {
		if c, err := l.Accept(); err == nil {
			c.Close()
		}
	}
}

// Cloudflare's names, where the agent and the test look for them. Every other one
// is 1.1.1.1.
func address(question []byte, six bool) net.IP {
	switch name := string(question); {
	case strings.Contains(name, "argotunnel") && six:
		return net.ParseIP("2606:4700:a0::1")
	case strings.Contains(name, "argotunnel"):
		return net.IPv4(198, 41, 192, 7).To4()
	case six:
		return nil
	case strings.Contains(name, "cftunnel"):
		return net.IPv4(104, 18, 0, 109).To4()
	}
	return net.IPv4(1, 1, 1, 1).To4()
}

func names() {
	l, err := net.ListenPacket("udp", "1.1.1.1:53")
	if err != nil {
		panic(err)
	}
	for {
		b := make([]byte, 512)
		n, from, err := l.ReadFrom(b)
		if err != nil || n < 17 {
			continue
		}
		end := 12
		for end < n && b[end] != 0 {
			end += int(b[end]) + 1
		}
		if end+5 > n {
			continue
		}
		question := b[12 : end+5]
		kind := question[len(question)-3]
		answer := append([]byte{b[0], b[1], 0x81, 0x80, 0, 1, 0, 0, 0, 0, 0, 0}, question...)
		if ip := address(question, kind == 28); ip != nil && (kind == 1 || kind == 28) {
			answer[7] = 1
			answer = append(answer, 0xc0, 12, 0, kind, 0, 1, 0, 0, 0, 60, 0, byte(len(ip)))
			answer = append(answer, ip...)
		}
		l.WriteTo(answer, from)
	}
}

func main() {
	switch os.Args[1] {
	case "outside":
		go names()
		go open(":7844")
		go open(":443")
		open(":80")
	case "listen":
		open(":8123")
	case "door":
		l, err := net.Listen("unix", os.Args[2])
		if err != nil {
			panic(err)
		}
		http.Serve(l, http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
			io.WriteString(w, "the front")
		}))
	case "try":
		// The same ways, by somebody with no wall: they are open.
		if err := dial("tcp", os.Args[2]); err != nil {
			panic(err)
		}
	default:
		tunnel()
	}
}
