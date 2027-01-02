extends RefCounted
# La prise locale qui relie le paysage à la partie (voir rust/src/serveur3d.rs).

signal recu(sorte: int, numero: int, contenu: PackedByteArray)
signal coupe()

var prise := StreamPeerTCP.new()
var reste := PackedByteArray()
var numero := 0
var cle := ""
var bonjour := false
var octets := 0

func ouvrir(port: int, mot: String) -> void:
	cle = mot
	prise.connect_to_host("127.0.0.1", port)

func demander(d: Dictionary) -> int:
	numero += 1
	d["n"] = numero
	_ecrire(d)
	return numero

func _ecrire(d: Dictionary) -> void:
	if prise.get_status() == StreamPeerTCP.STATUS_CONNECTED:
		prise.put_data((JSON.stringify(d) + "\n").to_utf8_buffer())

func ecouter() -> void:
	prise.poll()
	var s := prise.get_status()
	if s == StreamPeerTCP.STATUS_CONNECTED:
		if not bonjour:
			bonjour = true
			prise.set_no_delay(true)
			_ecrire({"t": "bonjour", "cle": cle})
			demander({"t": "etat"})
		var n := prise.get_available_bytes()
		if n > 0:
			var r := prise.get_partial_data(n)
			octets += r[1].size()
			reste.append_array(r[1])
			var p := 0
			while reste.size() - p >= 9:
				var l := reste.decode_u32(p)
				if reste.size() - p < 4 + l:
					break
				recu.emit(reste[p + 4], reste.decode_u32(p + 5), reste.slice(p + 9, p + 4 + l))
				p += 4 + l
			if p > 0:
				reste = reste.slice(p)
	elif bonjour or s == StreamPeerTCP.STATUS_ERROR:
		bonjour = false
		coupe.emit()
