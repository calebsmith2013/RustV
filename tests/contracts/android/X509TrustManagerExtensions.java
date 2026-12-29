// SPDX-License-Identifier: GPL-3.0-only
package android.net.http;

import android.os.Build;
import java.security.cert.CertificateException;
import java.security.cert.X509Certificate;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import javax.net.ssl.X509TrustManager;

// Only the Android overloads are stand-ins. The host JDK decodes and
// validates the certificates using the isolated trust store for this run.
public final class X509TrustManagerExtensions {
    private final X509TrustManager manager;

    public X509TrustManagerExtensions(X509TrustManager manager) {
        this.manager = manager;
    }

    private List<X509Certificate> check(X509Certificate[] chain, String auth, String host,
                                        boolean stapled) throws CertificateException {
        String expected = chain[0].getPublicKey().getAlgorithm().equals("RSA") ? "ECDHE_RSA" : "ECDHE_ECDSA";
        if (!auth.equals(expected)) {
            throw new CertificateException("unexpected authentication algorithm");
        }
        manager.checkServerTrusted(chain, auth);
        if (host.equals("null.test")) return null;
        if (host.equals("empty.test")) return Collections.emptyList();
        if (host.equals("status.test") && stapled == (Build.VERSION.SDK_INT >= 36)) {
            return Arrays.asList(chain);
        }
        if (host.equals("127.0.0.1") && !stapled) return Arrays.asList(chain);
        throw new CertificateException("application policy refused this host");
    }

    public List<X509Certificate> checkServerTrusted(X509Certificate[] chain, String auth, String host)
            throws CertificateException {
        return check(chain, auth, host, false);
    }

    public List<X509Certificate> checkServerTrusted(X509Certificate[] chain, byte[] status, byte[] sct,
                                                     String auth, String host) throws CertificateException {
        if (Build.VERSION.SDK_INT < 36 || sct != null || !Arrays.equals(status, new byte[]{1, 2, 3})) {
            throw new CertificateException("unexpected status data");
        }
        return check(chain, auth, host, true);
    }
}
