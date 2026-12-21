package app.folio.testsender;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;

/** Sends VIEW + grant-read to Folio for the bundled fixture EPUB (emulator L7 only). */
public class SenderActivity extends Activity {
    static final String INSPECT_SOCKET_EXTRA = "dev.rune.INSPECT_SOCKET";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        try {
            File dest = EpubProvider.epubFile(this);
            if (dest.getParentFile() != null) {
                dest.getParentFile().mkdirs();
            }
            try (InputStream in = getAssets().open("test.epub");
                    FileOutputStream out = new FileOutputStream(dest)) {
                byte[] buf = new byte[8192];
                int n;
                while ((n = in.read(buf)) > 0) {
                    out.write(buf, 0, n);
                }
            }
            Uri uri = Uri.parse("content://" + EpubProvider.AUTHORITY + "/" + dest.getName());

            Intent view =
                    new Intent(Intent.ACTION_VIEW)
                            .setDataAndType(uri, "application/epub+zip")
                            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                            .setClassName("app.folio", "app.folio.FolioActivity")
                            .putExtra(INSPECT_SOCKET_EXTRA, "localabstract:rune-inspect");
            startActivity(view);
        } catch (Exception e) {
            throw new RuntimeException(e);
        }
        finish();
    }
}