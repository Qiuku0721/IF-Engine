# Dot-sourced only by play.ps1 -Smoke in a fresh working directory.
function Save-MenuPreview($Name){
    $panel=$ui.Scene
    $panel.Measure([Windows.Size]::new(1280,720))
    $panel.Arrange([Windows.Rect]::new(0,0,1280,720))
    $panel.UpdateLayout()
    $bitmap=[Windows.Media.Imaging.RenderTargetBitmap]::new(1280,720,96,96,[Windows.Media.PixelFormats]::Pbgra32)
    $bitmap.Render($panel)
    $png=[Windows.Media.Imaging.PngBitmapEncoder]::new()
    $png.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bitmap))
    $stream=[IO.File]::Create("$PWD/$Name.png")
    try {$png.Save($stream)} finally {$stream.Dispose()}
}
function Invoke-MenuButton($Name){
    $ui[$Name].RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Button]::ClickEvent))
}
